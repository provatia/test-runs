# Performance

One command measures every budget of time and memory of `specs/kernel/performance`, `specs/platform/performance`, and `specs/player/performance`, and records each in [`baseline.md`](baseline.md):

```mermaid
flowchart LR
  idle{"Is the<br/>computer idle?"} -- "no" --> refuse["Say what<br/>keeps it busy"]
  idle -- "yes" --> start["Start a new<br/>environment, and<br/>check its limits"]
  start --> check["Make one check"] --> remove["Remove the<br/>environment"]
  remove --> still{"Still idle?"} -- "yes" --> record["Record it in<br/>baseline.md"]
  still -- "no" --> refuse
  record -- "next check" --> start
```

## Measuring

| Step | With OrbStack on a Mac | With Docker Engine on Linux |
|---|---|---|
| 1. Give the container runtime 4 CPUs of one core type and at least 4 GiB | `orbctl config set cpu 4`, `orbctl config set memory_mib 4096`, and `orbctl stop` | Its CPUs are the computer's. Where those are 16, `sudo chcpu --disable 4-15 && sudo systemctl restart docker` leaves it the first 4 until the next start |
| 2. Stop every container and build, close the applications, and connect the power | `docker stop $(docker ps --quiet)` | As on a Mac |
| 3. Build what is measured | `pnpm install`, `pnpm build`, and `pnpm exec playwright install chromium` | As on a Mac, but `pnpm exec playwright install --with-deps chromium`, which brings the libraries that Chromium needs |
| 4. Measure, in about two hours | `node performance/measure.ts` | As on a Mac |

The baseline is measured on the processor of a server. A save costs PostgreSQL 0.7 ms of an Apple M5 and 1.1 to 2.1 ms of a server's, so what a Mac measures shows whether a change made something slower, and not whether a budget is met.

[Docker Engine](https://docs.docker.com/engine/install/) is open source. OrbStack is free for personal use alone ([Licensing](https://docs.orbstack.dev/licensing)).

| Command | Does |
|---|---|
| `node performance/measure.ts` | Makes every check, and exits with status 1 when one misses its budget |
| `node performance/measure.ts operations player` | Makes the [checks](#checks) named, such as one that missed its budget narrowly |
| `node performance/measure.ts --short` | Shows in 15 minutes, on a busy computer too, that every check works, and exits with status 1 when one does not. Its results mean nothing, and are not recorded |
| `pnpm test` | Runs the tests of `test/`, among those of the repository's checks |
| `docker compose --file performance/environment/compose.yaml down --volumes --remove-orphans` | Removes the environment that a killed run left |

The computer is idle when its programs together use at most 1 CPU for 10 seconds and no container runs. A check after which it is busy for 5 minutes is not recorded, since what is running may have run during it.

## Checks

| Check | Measures | Minutes |
|---|---|---|
| `operations` | Each budgeted operation on one instance, with its CPU time, and saves on two | 40 |
| `simultaneous-start` | Attempts that start at once, from the first second | 2 |
| `examination-ends`, `time-limits-elapse` | 3,000 and 9,000 attempts that end at once, while another delivery saves | 5, 8 |
| `prompt-answers` | How soon a waiting request on one instance reports a change made through the other | 5 |
| `waiting-requests` | 10,000 candidates and 1,000 clients waiting: the connections and the memory of the instance | 6 |
| `package-imports` | Four packages of 120 MB imported at once, and the memory of the instance; how long the largest documents of a package take | 2 |
| `entry`, `admission`, `finish`, `platform-waits` | 4,500 candidates who enter, 1,000 admitted at once, 1,000 whose examination ends, or is closed, while they follow their attempts, and 1,000 who wait while 12 are admitted or refused, waiting on either instance | 5, 3, 5, 5 |
| `reading` | Saves of one organisation's candidates, and the lists that another reads of its results, while one address keeps 2,000 lists and exports of a third's open | 8 |
| `cohort-scores` | The cohort scores of 1,000 completed attempts, from the close of their examination until the last is written | 2 |
| `player` | The player on its reference device, five times | 4 |

What a count can show is a test instead, which CI runs: what a request sends, reads, and writes, and how that grows with tests and deliveries ([`growth.rs`](../crates/provatia-kernel/tests/kernel/growth.rs)), and the size of the code of each page (`pnpm check-bundle-size`, and the player's [code loaded before the first item](../packages/player/README.md#tests)).

An operator plans with what these measurements and counts come to: the kernel's [Capacity](../docs/kernel.md#capacity) and [Growth](../docs/kernel.md#growth), the assessment platform's [Growth](../docs/platform.md#growth) and [Memory](../docs/platform.md#memory), and the LTI tool's [Growth](../docs/lti-tool.md#growth).

## Environments

Each check has an environment of its own, so that none measures what another left. The assessment platform's checks add its two instances and its database:

```mermaid
flowchart LR
  k6["k6, the load"]
  subgraph cpu0["CPU 0"]
    k1["kernel-1<br/>0.5 CPUs, 640 MiB"]
    k2["kernel-2<br/>0.5 CPUs, 640 MiB"]
  end
  subgraph cpu12["CPUs 1 and 2"]
    pg[("postgres<br/>1.5 CPUs, 1 GiB, of which<br/>256 MiB the write-ahead log")]
    platform2["platform-2<br/>0.5 CPUs, 256 MiB"]
  end
  subgraph cpu3["CPU 3"]
    platform["platform<br/>0.5 CPUs, 256 MiB"]
    ppg[("platform-postgres<br/>0.5 CPUs, 512 MiB")]
  end
  k6 --> k1 & k2
  k6 --> platform
  k1 & k2 --> pg
  platform & platform2 --> ppg
  platform & platform2 -- nginx --> k1 & k2
```

k6 and nginx run on all four. The write-ahead log is in memory, so a latency leaves out the flush of a disk, which [Write-ahead log flush](../docs/installing.md#write-ahead-log-flush) tells an operator to add.

## Budgets

| When | Do |
|---|---|
| A budget is chosen | State in the `design.md` of its change where its value comes from: what a person notices, or what another budget already demands. Choose it before it is measured |
| A count that a test asserts is measured below its budget | Lower the budget to the count, with a margin stated beside it, so that growth fails CI ([design decision](../openspec/changes/archive/2026-12-25-provatia/design.md) "Budgets are chosen before they are measured, and measured from the first item on"). A timing budget stays as chosen |
| A result is within 20 % of its budget | Make its check again before relying on it. Compare two 99th percentiles only between repeated runs |
| A budget is missed | Find the cause with a run that differs in that alone, and correct it. The budget stays |
| A budget, a limit, or what a request does changes | Make again the checks it touches |

## Layout

| Path | Holds |
|---|---|
| `measure.ts` | The command |
| `checks/` | What each check prepares, drives, and compares |
| `k6/` | The loads, in scripts k6 runs, and the budgets they are held to |
| `lib/` | What the checks share |
| `test/` | The tests of `lib/`, and that the budgets of `k6/` are those of the spec |
| `environment/` | The services of both environments |
