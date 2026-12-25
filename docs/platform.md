# Assessment platform

How to run the assessment platform, the binary `provatia-platform`, and why it works as it does. The [API guide](platform-api/README.md) covers its HTTP API, and the specs `platform/` what it does.

```mermaid
flowchart LR
  staff["Staff member's browser"] -- "pages, /v1" --> platform
  candidate["Candidate's browser"] -- "/candidate, /v1/entry" --> platform
  service["Proctoring service, scoring engine"] -- "/v1, platform credential" --> platform
  platform["Assessment platform<br/>any number of instances"] --> db[("PostgreSQL of its own")]
  platform -- "API credential of each organisation" --> kernel["Kernel"]
  candidate -- "the attempt, candidate session token" --> kernel
```

Who changes the code starts at the [crate's README](../crates/provatia-platform/README.md), and finds the reasons from [The life of an examination](#the-life-of-an-examination) on.

## Configuration

A command reads only the variables its row of "Read by" names; `openapi` reads none. When one is missing or invalid, the command stops before it does anything, with exit status 2 and a message that names the variable and not its value. A command that refuses what it is given, or what it finds in the database or the kernel, changes nothing and exits with status 2 too: run again as it is, it refuses again. One that fails otherwise, as at a database that does not answer, exits with status 1.

| Variable | Read by | Required | Value |
|---|---|---|---|
| `PROVATIA_PLATFORM_DATABASE_URL` | Every command | Yes | The `postgres://` URL of the platform's own database, of PostgreSQL 17 or later, whose user owns it and has `CREATEROLE`, since the migrations create [three roles](#organisation-isolation). `sqlx` takes what the URL leaves out from the libpq variables. A database on another machine is given with `?sslmode=verify-full`, or with `?sslmode=disable` for plain text inside a private network: each command refuses to start, with exit status 2, on a URL that states neither, since the connection would go on unencrypted when the server offers no TLS, and trust any certificate |
| `PROVATIA_PLATFORM_KERNEL_URL` | `serve`, `organization create`, `organization replace-credential` | Yes | The kernel's base URL, such as `https://kernel.example`, without a user name, a password, a path, a query, or a fragment; candidates' browsers reach the kernel at it too, and ask for its paths at the root of its origin |
| `PROVATIA_PLATFORM_PUBLIC_URL` | `serve`, `staff create-administrator`, `staff reset` | Yes | The staff interface's base URL as browsers reach it, such as `https://platform.example/`, without a path, since the interfaces are served at the root of their origin. A [sign-in link](platform-api/staff.md#sign-in-link) is a page under it, and a [changing request with a staff session](platform-api/conventions.md#requests-from-another-origin) is accepted from its origin alone |
| `PROVATIA_PLATFORM_SECRET_KEY` | `serve`, `organization create`, `organization replace-credential`, `organization rotate-report-key`, `organization revoke-report-key`, `replace-key`, `replace-lost-key` | Yes | The key that seals, with AES-256-GCM, the secrets the platform reads back: 32 bytes in base64, as `openssl rand -base64 32` prints. The first command records which key it is, and one given another refuses to start ([Replacing the key](#replacing-the-key), [Losing the key](#losing-the-key)) |
| `PROVATIA_PLATFORM_SECOND_SECRET_KEY` | As the key before | `replace-key` alone | A second key, whose sealed secrets are read and under which nothing is sealed, while the [key is replaced](#replacing-the-key) |
| `PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY` | `serve` | Yes | The absolute path of the staff interface's bundle, `packages/staff-interface/dist` |
| `PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY` | `serve` | Yes | The absolute path of the candidate interface's bundle, `packages/candidate-interface/dist` |
| `PROVATIA_PLATFORM_FONT_DIRECTORY` | `serve` | Yes | The absolute path of the fonts the [documents of score reports](platform-api/results.md#score-reports) are drawn in: the directory `fetched/` beside `crates/provatia-platform/fonts/fetch-fonts.sh`, which fetches them. `serve` reads them as it starts, and refuses, with exit status 2, a directory that lacks one |
| `PROVATIA_PLATFORM_LISTEN_ADDRESS` | `serve` | No | The address and port to listen on; `0.0.0.0:8082` when unset |
| `PROVATIA_PLATFORM_OTLP_ENDPOINT` | `serve` | No | The collector that [traces and metrics](#logs-and-telemetry) are exported to; nothing is exported when unset |

## Commands

| Command | Does |
|---|---|
| `provatia-platform migrate` | Applies the migrations the database lacks, and prints `migrated` |
| `provatia-platform serve` | Serves the API, the [health endpoints](#health), and the [pages](#pages) until `SIGINT` or `SIGTERM`. It refuses, with exit status 2, a database that lacks a migration of its release, or holds one as it stood before an edit |
| `provatia-platform organization create --name <name>` | Creates an [organisation](#organisations) bound to the tenant of the API credential on the first line of standard input, and prints its identifier |
| `provatia-platform organization list` | Prints each organisation as a JSON object on a line of its own: its identifier, name, tenant, and `created_at` |
| `provatia-platform organization rename --organization <organization> --name <name>` | Gives the organisation another name, which candidates read once their access code is accepted, and score reports issued from then on hold; those issued keep the name they were issued with |
| `provatia-platform organization replace-credential --organization <organization>` | Replaces the organisation's API credential with the one on standard input |
| `provatia-platform organization remove --organization <organization> [--even-if-published]` | [Removes the organisation](#removing-an-organisation) with everything the platform stores of it, and prints its tenant |
| `provatia-platform organization rotate-report-key --organization <organization>` | Stores a new [report key](platform-api/results.md#score-reports) of the organisation, published at once and signing from a minute after, and prints its identifier |
| `provatia-platform organization revoke-report-key --organization <organization> --key <key>` | Signs each issued report the earlier key signed again under the current one, keeping its number, and then removes the key from the key set and erases its private part. It refuses, with exit status 2, the current key and one newer. Run again after an interruption, it goes on |
| `provatia-platform staff create-administrator --organization <organization> --email-address <address> --display-name <name>` | Creates an administrator, and prints their [invitation link](#creating-the-first-administrator) |
| `provatia-platform staff reset --email-address <address>` | Resets a staff member's sign-in, and prints their [reset link](#recovering-a-staff-members-sign-in) |
| `provatia-platform replace-key` | Seals every stored secret again under the first key, in the place of the second, [while instances serve](#replacing-the-key), and prints how many |
| `provatia-platform replace-lost-key` | Records another key in the place of one that is [lost](#losing-the-key) |
| `provatia-platform openapi` | Prints the API's OpenAPI description |
| `provatia-platform --version` | Prints the version of the release |

From a checkout, with the [local services](../local-services/README.md) and a kernel [run locally](../README.md#run-the-kernel-locally), these commands serve the platform and both interfaces on port 8082. The database records the first key it is given, so this development key stays with it:

```sh
pnpm build
export PROVATIA_PLATFORM_DATABASE_URL=postgres://provatia:provatia@127.0.0.1:5433/provatia_platform
export PROVATIA_PLATFORM_KERNEL_URL=http://127.0.0.1:8080
export PROVATIA_PLATFORM_PUBLIC_URL=http://127.0.0.1:8082/
export PROVATIA_PLATFORM_SECRET_KEY=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=
export PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY=$PWD/packages/staff-interface/dist
export PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY=$PWD/packages/candidate-interface/dist
export PROVATIA_PLATFORM_FONT_DIRECTORY=$PWD/crates/provatia-platform/fonts/fetched
crates/provatia-platform/fonts/fetch-fonts.sh
cargo run --package provatia-platform -- migrate
cargo run --package provatia-platform -- serve
```

## Installation

The repository's `Dockerfile` builds the release image, its target `platform`, as it builds the [kernel's](kernel.md#installation): on `scratch`, with the executable, the certificate authorities, the bundles of both interfaces, and the fonts of score reports, which its build fetches, with their licence among the notices of `/usr/share/doc/provatia-platform/`, run as the user and group 10001, on port 8082. `pnpm build` writes the bundles first:

```sh
docker build --target platform --tag provatia-platform .
```

`local-services/installation.yaml` installs it beside the kernel as the service `platform`. Continuing the [kernel's installation](kernel.md#installation), which applies the platform's migrations too, the operator binds an organisation to a tenant and creates its first administrator, whose invitation link the last command prints:

```sh
credential=$(installation run --rm --no-deps kernel credential issue --tenant "$tenant" \
  --scope content:read --scope content:write --scope deliveries:read --scope deliveries:write \
  --scope attempts:read --scope attempts:write --scope events:read --scope results:read --scope results:score)
organization=$(installation run --rm --no-deps --interactive platform organization create \
  --name "Example School" <<<"$credential")
installation run --rm --no-deps platform staff create-administrator --organization "$organization" \
  --email-address rina@example.org --display-name "Rina Halim"
```

A proxy publishes it as it publishes the kernel, with the bounds of [In front of the services](kernel.md#in-front-of-the-services): a candidate who waits takes 52 kB of an instance ([Memory](#memory)).

To go on when a machine is lost, run two instances on two hosts, and keep the platform's database on the servers of the kernel's: one promoted standby then holds both as of one moment ([Losing a machine](kernel.md#losing-a-machine)).

An upgrade, which follows [the kernel's](kernel.md#upgrades), stops every instance, runs `provatia-platform migrate` of the new release, and starts the new instances. Attempts go on in the kernel meanwhile. No command undoes a migration, so [back up](#backup) the database once the instances have stopped; when the upgrade fails, restore that backup, and start the instances of the earlier release.

## Pages

| Path | Served |
|---|---|
| `/v1`, `/health` | The API and the health endpoints |
| `/candidate/` | The candidate interface; at `/candidate/#` and an [access code](platform-api/examinations.md#access-codes), as a printed QR code gives it, the same, entered with that code; at `/candidate/board.html` the [score board](platform-api/results.md#score-board); and at `/candidate/quit.html` the page that [Safe Exam Browser](platform-api/examinations.md#safe-exam-browser) leaves at, which says that the examination is over |
| `/reports/` | The lookup page of [score reports](platform-api/results.md#score-reports), into which a number is typed, and under it at a report's number, from the candidate interface's bundle |
| Every other | The staff interface, whose page shows the screen of the path |

The files under `assets/` are named after their content and kept by a browser for a year; any other is asked for again before each use. Each page has a content security policy that names the platform's origin and the kernel's, as the [player guide](player.md#portable-custom-interactions) requires of a host page, with the hashes of the frame scripts of portable custom interactions from the bundle's `frame-script-hashes.json`; `serve` refuses a bundle without that file. No other site may frame a page, and none, the kernel included, is told the address of the page a request comes from.

## Organisations

An organisation is bound to one tenant of the kernel, and a tenant to one organisation, through an API credential with these scopes ([Kernel](kernel.md#commands)):

`content:read`, `content:write`, `deliveries:read`, `deliveries:write`, `attempts:read`, `attempts:write`, `results:read`, `results:score`, `events:read`

The credential is given on standard input, where it enters neither the shell's history nor the process list:

```sh
provatia-platform organization create --name "Northfield Examinations Board" < credential.txt
```

| Command | Refuses, changing nothing | Then |
|---|---|---|
| `create` | A credential the kernel does not return or that lacks a scope, and a tenant that has an organisation, which it names | The credential is stored sealed |
| `replace-credential` | The same, and a credential of another tenant | The next request to the kernel carries the new one, so the old one may be revoked |
| `remove` | An organisation with a published examination, which it names, unless given `--even-if-published` | Every row of the organisation is gone, its audit trail included, and the command prints its tenant; the kernel keeps the tenant's content, deliveries, attempts, and results |

Give the organisation's tenant no other API credential with `attempts:write`, and the organisation's to no other client: the kernel starts an attempt for whoever holds one, with no access code, window, or invigilator's admission, and the organisation's audit trail does not show it.

### What an organisation uses

The kernel tells [how many attempts started in a month, and how many bytes are stored](kernel-api/operator.md#reading-the-use-of-a-tenant), of the tenant that `organization list` prints with each organisation. Nothing the platform itself holds is in those bytes, such as the photos of candidates.

### Suspending an organisation

To stop serving an organisation, as one that does not pay or does harm, [suspend its tenant](kernel-api/operator.md#suspending-and-reinstating-a-tenant) in the kernel, and reinstate it to go on. The platform has no suspension of its own:

| Meanwhile | Is |
|---|---|
| A request that needs the kernel | Refused with 403 and `organization_suspended`. Staff read that the service is suspended and to ask who runs the installation, and candidates to ask whoever gave them the access code; no candidate is told why |
| Any other request, such as a sign-in or a list of candidates | Served |
| An open attempt | Kept, and its time goes on: one whose time ends meanwhile is completed. The page holds the answers given meanwhile on the candidate's device, and sends them once the tenant is reinstated; one whose question's time has ended by then is refused |
| Time lost by an open attempt | Given back by an invigilator, who [grants time](platform-api/invigilation.md#granting-time) once the tenant is reinstated |
| [Work no request triggers](#queued-work), and the [kernel's events](#following-the-kernel) | Held back, with no failure counted and no lag reported, and carried out within 5 minutes of the reinstatement |

### Removing an organisation

An organisation whose service ends as agreed has its examinations closed by its staff, and [everything it holds taken out](platform-api/data-export.md#an-organisation), before it is removed. Both need the kernel, which refuses them for a suspended tenant, so a suspended organisation is removed without them, or reinstated for them:

1. Leave the tenant suspended, so that no candidate goes on with an attempt nobody would see the result of.
2. Remove the organisation with `--even-if-published`. Its published examinations go with it.
3. Read [what the tenant used](#what-an-organisation-uses) for its last bill, and [delete it](kernel.md#deleting-a-tenant) in the kernel with `--even-if-open`, which deletes the content, deliveries, attempts, and results.

The removal and the deletion stay apart because each has a database of its own, and the platform reaches the kernel through its API alone; this order, which holds for every organisation, leaves nobody signed in to the platform and nothing following the tenant.

## Creating the first administrator

```sh
provatia-platform staff create-administrator --organization org_01m92pkxq2ebc9va3d6mefk9v4 \
  --email-address rina@example.org --display-name "Rina Halim"
```

The command prints an invitation link, which the operator hands to the administrator: through it they set a password and enrol in two-step verification, once, within 72 hours. An email address belongs to one staff member of the installation.

What the administrator does from there is in the [staff guide](staff-guide.md).

## Recovering a staff member's sign-in

An administrator resets the sign-in of a staff member who lost their authenticator or their password ([Staff members](platform-api/staff.md#staff-members)). When no administrator of an organisation can sign in, the operator resets one's:

```sh
provatia-platform staff reset --email-address rina@example.org
```

A reset removes the password and the two-step verification secret, and ends the staff sessions, the device cookies, and the counts of failed sign-ins, so that the staff member signs in again only through the reset link the command prints, usable once within 24 hours.

## Replacing the key

A key that too many people have read, or that is due for a change, is replaced by another without the loss of a secret. Each step waits until the one before has reached every instance:

| Step | `PROVATIA_PLATFORM_SECRET_KEY` | `PROVATIA_PLATFORM_SECOND_SECRET_KEY` | Instances |
|---|---|---|---|
| 1. Start each instance anew | The old key | The new key | Seal under the old, read both |
| 2. Start each instance anew | The new key | The old key | Seal under the new, read both |
| 3. Run `provatia-platform replace-key` | The new key | The old key | Go on serving |
| 4. After 24 hours, start each instance anew | The new key | Unset | Read the new alone |

An installation that stops while it is updated begins with step 2.

`replace-key` seals again 100 secrets a transaction, passes over a row that a request holds, and comes back to it. It ends once nothing is left under the old key, and prints `left under the second key: 0`. Interrupted, it is run again and goes on. Until it has ended, an instance that is given the new key alone refuses to start.

The old key is destroyed after step 4, with the exception of the copy that opens a [backup](#backup) from before step 3. The 24 hours are those in which a publication repeated with its `Idempotency-Key` is recognised by a digest under the old key.

## Losing the key

A secret sealed under a lost key opens under no other, so the key is [backed up](#backup) with the database. An installation goes on without it: stop every instance, set `PROVATIA_PLATFORM_SECRET_KEY` to a new key, record it, and have the secrets replaced:

```sh
provatia-platform replace-lost-key
```

| Sealed under the lost key | Until it is replaced | Replaced by |
|---|---|---|
| An organisation's API credential | Every request of the organisation to the kernel fails, a candidate's start included | The operator, with `organization replace-credential` |
| A staff member's two-step verification secret | The staff member cannot sign in | The operator, with `staff reset` for one administrator of each organisation, who resets the others |
| An entry's access code | The code admits no one, and cannot be shown | An invigilator, who [replaces](platform-api/examinations.md#access-codes) it |
| An organisation's report key | No report of the organisation is issued; those issued still verify, since the key set holds public parts alone | The operator, with `organization rotate-report-key` |
| A candidate's photo | The record is shown without it | A staff member, who [stores](platform-api/candidates.md#photos) it again |
| The secret of a start code | The code reads as not released, and no candidate starts with one | A coordinator, whose next [release](platform-api/admission.md#start-codes) draws another |
| The quit password of a draft taken in Safe Exam Browser | None is needed yet | The next read of it, or of the draft's [configuration](platform-api/examinations.md#safe-exam-browser), draws another, so staff open the configuration on the reference computer again, and list the keys it computes |
| The quit password of a published examination | It cannot be read, and the browser is left by the quit link alone | Nothing, since the published configuration holds its SHA-256: an invigilator [moves](platform-api/examinations.md#moving-an-entry) the entries to another examination |

Run while the recorded key is at hand, the command leaves the same secrets unreadable: a key that is not lost is [replaced](#replacing-the-key).

## Instances

Any number of instances serves one database, behind a proxy that needs no session affinity. Each event of the kernel and each queued row takes effect once, and a change of an entry's state wakes the requests that wait for it on every instance, through the channel `provatia_entry`.

On `SIGINT` or `SIGTERM` an instance answers readiness with 503 and accepts connections for 5 s more; then it answers each waiting request with the state it reads, lets the requests in progress finish within 20 s, notifies the other instances of the changes they made, and exits with status 0.

## Backup

The database is backed up and restored as the [kernel's](kernel.md#backup) is, the sequence of its events included, with the key of `PROVATIA_PLATFORM_SECRET_KEY`, kept apart from it: whoever holds both reads every sealed secret.

The two databases are restored to one moment, since each names what the other holds: by continuous archiving of both with the same `recovery_target_time` (PostgreSQL documentation, "19.5.6. Recovery Target"), which one archive does where [one server holds both](kernel.md#setting-up-the-servers), or from dumps taken while no instance of either serves.

| Restored to the earlier moment | After the restoration |
|---|---|
| The assessment platform | The kernel holds attempts that no entry names, which no one can mark, release, or find by a name |
| The kernel | Entries name attempts and deliveries the kernel does not hold. The platform misses the kernel's new events unless the sequence of the kernel's was [moved on](kernel.md#backup) |

What was ended after the backup is back, so end it again: remove the organisations and revoke the report keys that were, before the first instance starts, and then erase the candidate records, deactivate the staff members, remove the names of those who left, revoke the platform credentials, and remove the photos. Keep a record of these acts apart from the backup.

An instance that starts deletes each closed examination whose [retention](platform-api/examinations.md#retention-of-closed-examinations) has passed, by the retention as it was at the backup, though an administrator took it away since. Run `UPDATE organizations SET examination_retention_set_at = now() WHERE examination_retention_set_at IS NOT NULL` as the database's superuser before the first instance starts: nothing is then deleted for 7 days, in which the administrators look at theirs.

## Health

| Endpoint | Answers |
|---|---|
| `GET /health/live` | 200 while the process runs |
| `GET /health/ready` | 200 when the database answers within 1 s; 503 otherwise, and from a termination signal on |

Readiness does not ask the kernel: staff members still sign in while it cannot be reached.

## Logs and telemetry

The log is on standard output, one JSON object a line, with the fields of the [kernel's records](kernel.md#logs-and-telemetry) but `tenant` and `attempt`; the `actor` of a request is a staff member, a platform credential, or an entry. No record, metric, or trace holds a secret, an access code, or a candidate's name or reference.

A record at the level `info` says once that an organisation is [suspended](#suspending-an-organisation) and not followed until its tenant is reinstated. Another, `an import named addresses of other organisations`, names the `actor` of a refused import of staff members and in how many `rows` it had such an address: one who causes it again and again, or with many rows, may be sounding out who works elsewhere.

| Warning or error | Means |
|---|---|
| `the kernel's events after those applied are deleted; its resources are read again` | The platform had not followed the kernel for 90 days ([Following the kernel](#following-the-kernel)) |
| `following the kernel failed` | An organisation's events are not applied: attempts do not complete, and nothing new is there to mark. It is tried again after 1 to 30 seconds |
| `a queued row was not processed` | Work no request triggers failed, for the `organization` and the `kind` it names. It is tried again after 15 seconds to 4 minutes |
| `the kernel did not serve a request` | A request was answered with 503 and `kernel_unavailable` |
| `the kernel refused a request of the assessment platform` | The API credential was revoked or lacks a scope, or the two releases do not fit |
| `the database cannot be read` | Readiness answers 503 |
| `the database server does not answer, and a request was given up` | The server, its host, or the network to it failed without closing the connections |

With `PROVATIA_PLATFORM_OTLP_ENDPOINT` set, the platform exports spans and request durations as the kernel does, as the service `provatia-platform`, with its requests to the kernel as children of the span of the request that made them, and:

| Metric | Is |
|---|---|
| `provatia.kernel.requests` | Requests to the kernel, by `outcome`: `answered`, `refused`, or `failed` |
| `provatia.platform.sign_ins` | Sign-ins, by `outcome`: `accepted`, `refused`, or `failed` |
| `provatia.queue.failures` | Failures of [queued work](#queued-work), by `provatia.queue`, the kind of work |
| `provatia.platform.entries.waiting` | The entries waiting, over every organisation, read every 5 seconds by each instance |
| `provatia.platform.event_log.lag` | Seconds each `organization`'s follower is behind the kernel's event log; a quiet log reports up to the 55 s of a waiting read, and a [suspended](#suspending-an-organisation) organisation nothing |
| `provatia.db.client.connection.utilization` | The share of an instance's 10 pooled connections in use, from 0 to 1, with the attribute `db.client.connection.pool.name` `main` |

## The life of an examination

The API guide draws the states of an [examination](platform-api/examinations.md), of an [entry](platform-api/admission.md), and of a [response to mark](platform-api/marking.md), and what moves each. The reasons behind them:

| Decision | Reason |
|---|---|
| The platform never acts on `ends_at`; it closes the examination when the kernel's event log says that the delivery is closed | The kernel completes the attempts by its own clock, so a platform whose clock runs ahead ends none early |
| An examination may admit each entry as its access code is accepted, with no invigilator | A simulation is taken when its candidate chooses; the [threat model](threat-model.md#limits) says what that gives up |
| An admission asks nothing of the kernel; the candidate's Start has it start the attempt | The time runs from when the candidate has read their details and the examination, and an invigilator admits a room of any size in one transaction |
| The entries that wait, or are admitted with no open attempt, are refused 10 seconds after `closes_at`, and no attempt is started from `closes_at` on | A start asked of the kernel just before is recorded first |
| A close on request terminates every attempt the kernel holds open, one no entry names included | A start whose commit failed, or whose entry was refused meanwhile, leaves such an attempt, with which the delivery could not be deleted |
| No attempt starts while every attempt of the examination is suspended | A candidate who presses Start during a fire alarm would otherwise begin as the others stop; a start that passed the check as the suspension began suspends its own attempt |
| An entry token that a refusal, a withdrawal, a completion, or a later one ended [says so](platform-api/admission.md#entry-tokens) until it expires, to any later request too | A phone sleeps and a connection drops. Refused with 401, as one that has expired is, the candidate of an attempt left open overnight would be told that somebody else entered their code |
| From when a close is asked for, the examination takes no change that a closed one does not | A delivery once closed stays closed, so a window moved later would admit nobody |
| An access code is stored sealed, and as a digest keyed by the secret key, by which the entry is found | It has 60 bits: a digest without a key would give every code back to who tries all 2^60 |
| A release reads no result from the kernel | Results are final once each completion is applied and each response settled |

## Test templates

The [test templates](platform-api/item-bank.md#test-templates) are compiled into the release, the same for every organisation, and there is nothing to set up. The [format sheets](../programmes/README.md#test-templates) of the testing programmes are their source, and the scripts of these check how they score, which is why an organisation cannot change one.

The kernel holds a test made from a template as a document of its own, so a later release that changes the template changes no such test. The platform keeps beside it only the identifier of its template, from which a new examination takes its cohort scores, as the release that runs states them. What a release may therefore [never change](releasing.md#compatibility) of a template stands with the other surfaces.

## Requests to the kernel

The kernel carries out a request in a transaction the platform does not share. When its answer, or the platform's commit, is lost, the request is answered with a failure, and the platform must still end up knowing what the kernel did:

```mermaid
sequenceDiagram
  participant client as Client
  participant platform as Assessment platform
  participant kernel as Kernel
  participant queue as Queue
  client->>platform: request
  platform->>platform: 1. store what is asked, and who asks
  platform->>kernel: 2. ask, under an idempotency key
  kernel-->>platform: answer
  platform->>platform: 3. one transaction: the change, its audit record and events, the stored row settled
  platform-->>client: answer
  Note over platform,queue: when 2 or 3 fails, the row stays
  queue->>kernel: 2 minutes later: was it carried out?
  queue->>platform: yes: record it, for who asked. No: drop it
```

- A request repeated by its client has the effect of one: the kernel answers it as it answered the first.
- The queue waits 2 minutes, `SETTLING_TIME`, since a request to the kernel is given up after 30 seconds.
- The queue asks for nothing that was not carried out, since an attempt suspended minutes after its request failed would surprise the room, but for what stands without the kernel's answer: a refusal outside Safe Exam Browser, a start in a suspension of its examination, a move, and the deletion of an examination whose retention has passed.

| What is asked | Stored in | The kernel carried it out when |
|---|---|---|
| A new `ends_at` or `part_schedule`, or new `browser_exam_keys` | `kernel_requests` | The delivery has it. Of two changes at once neither request knows which came last, so each one recorded counts in `end_changes`, and a request that finds the count moved asks again |
| A close, or a deletion, of an examination | `kernel_requests` | The delivery is closed, or gone |
| A publication | `publications` | The kernel holds a delivery titled with the examination's identifier that the examination does not name. It is deleted 25 hours later, when the idempotency key that gives it to a repeat has ended |
| A suspension, a resumption, time, or a termination | `interventions` | The attempt's activity trail holds more entries of the act than are recorded |
| The suspension of an attempt outside Safe Exam Browser, or of one started in a suspension of its examination, and the completion of a moved entry's | `interventions` | It answers so: the queue asks again until it does |
| A rescoring | `rescorings` | The delivery lists the item version more often than it is recorded |
| A mark that settles its response | `marks`, pending | The result has its scores. A pending mark counts as none, and its response goes to no other marker |
| A correction of a score | `corrections`, pending | The result has its score |
| The deletion of a content object | `content_deletions` | The kernel holds it no more |
| The erasure of a candidate | `erasures` | See [Erasing a candidate](#erasing-a-candidate) |
| The import of a package, an assembly, a test made from a template, a question, a passage, a question set, an exchange of questions, and an outcome given where a CAT engine left it out | `unconfirmed_records` | The platform cannot tell: nothing the kernel lists names the request that made it. Its audit record, written before the kernel is asked, enters the trail as an [`_unconfirmed`](#audit-records-and-events) one, and the cohort scores of the attempt given an outcome are due again |
| What a preview creates | `previews` | The kernel holds a test, an item, or a delivery named `preview-<identifier>`, which is deleted |

A start stores nothing before the kernel is asked: asked to start an attempt of a candidate who has one open, the kernel returns that one. An import or a test whose outcome is not known leaves no event either, though its content may be in the item bank; repeated with the same `Idempotency-Key`, it is recorded and has its events.

## Publication

The delivery of an examination is created under an idempotency key formed from the examination's identifier and a digest, keyed by the secret key, of the test, its version, `ends_at`, and the credentials of its CAT engines. The access codes, the entry numbers, the QTI identifiers of the items the test version pins, from the description the publication read, and the state `published` are then committed together, unless the draft was changed meanwhile to one whose key differs. An examination read alone looks up its own items, but those it lists for linking, among those identifiers, so that it reads only the rows of the examinations it names.

## Following the kernel

Every instance reads the event log of each organisation's tenant after the position stored for it, waiting up to 55 seconds for an event. A page of up to 100 events is applied in two steps:

```mermaid
flowchart LR
  read["Read after<br/>the stored position"] --> ask["Ask the kernel what the events need:<br/>revoke tokens, read results"]
  ask --> apply["One transaction: apply them,<br/>and move the position from where it was read"]
  apply -- "moved" --> read
  apply -- "another instance moved it first:<br/>nothing is applied" --> read
```

| Event | Effect |
|---|---|
| `attempt.completed` | The attempt's candidate session tokens are revoked, its entry is completed, who completed the attempt is kept, [for its candidate](platform-api/admission.md#entry-tokens), and each item that awaits a score becomes a response to mark, and the result's numeric test outcomes are kept, and the breaks its candidate took where they are granted any, and the ranks of its examination are due again; in an examination whose results are released at completion, the entry is released, after the first release has given the delivery its review policy, and, where no item awaits a mark, after its abilities are written, unless its candidates may cancel a result, which releases it as they keep it; where the examination shows solutions at completion, the attempt is given its own as its entry is released |
| `result.finalized` | An event of the organisation's own, naming the entry; the result's numeric test outcomes are kept, and the ranks of its examination are due again |
| `result.revised` | The result's numeric test outcomes are kept, with whether a rescoring [left a score](platform-api/results.md#a-score-a-rescoring-left) in it, and the ranks of its examination are due again; in an examination whose results are released at completion, a result has its abilities written once no response of it awaits a mark, and again when its scores change |
| `delivery.closed` | The examination is closed, unless a close of it is at work; one whose candidates read solutions and that released a result at completion has its delivery show them from then on |
| `delivery.rescored` | `examination.rescored` is recorded |
| `candidate.removed` | The erasure it names completes |

When the kernel has deleted the events after the stored position, which takes 90 days, the follower does what the [kernel's guide](kernel-api/events.md#how-long-events-are-kept) says, and logs a warning. It reads the result of each attempt whose result it does not know to be final, and of each completed in a delivery still open whose start was not recorded, the revision of each result it knows to be final, 100 attempts a request, the delivery of each published examination, and asks again for each erasure, applies what they show as their events would have been, and goes on from the log's end. The kernel does not show whether a rescoring has ended meanwhile, so the cohort scores of every closed examination are computed again, and the end leaves no `examination.rescored`.

When the kernel fails for an event, those before it are applied. An attempt that another client has had erased in the kernel completes its entry, with nothing to mark. An attempt may be completed before the request that started it has recorded it: the follower then asks the kernel whose attempt it is and records the start itself, as that of the candidate's admitted entry, and the request finds it recorded. An event of an attempt no entry names is passed over only when the candidate has no admitted entry in the examination, or from when a close of it is asked for, after which no start is recorded.

### What to watch

Thresholds to begin with, beside that of failed requests, which is the [kernel's](kernel.md#what-to-watch):

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `provatia.kernel.requests` with the `outcome` `failed` | The kernel does not answer, and candidates cannot start | An increase in each of 2 minutes. A request answered with 503 is repeated, so one failure passes | Look at the kernel's [health](kernel.md#health) and the network to it |
| `provatia.platform.event_log.lag` of an organisation | Its kernel events are not applied: attempts do not complete, and nothing new is there to mark | Above 120 seconds. A quiet log reports up to 55, and a read that failed is tried again after 30 at most | Read the log for `following the kernel failed`, which gives the cause |
| `provatia.db.client.connection.utilization` of an instance | Its requests hold every connection: the database is slow, or the instance has too much to do | Above 0.9 for 1 minute. At 1 a request waits for a connection, and is refused after 10 seconds | Look at the load of the database server. While it has room, run another instance |
| `provatia.queue.failures` | [Work no request triggers](#queued-work) fails: an examination does not close, a mark does not reach the kernel, or whatever else the kind names | An increase of one kind in each of 2 spans of 6 minutes. Work that keeps failing is tried again within that time, and a passing cause is over by the second | End the cause that the log names in `a queued row was not processed`, with the `organization`; the work follows by itself |
| `provatia.platform.sign_ins` with the `outcome` `refused` | Somebody guesses passwords, or many staff members mistype | More refused than accepted over 15 minutes, which mistyping seldom gives | Find in the proxy's log the address most of them come from, and refuse it there |

`provatia.platform.entries.waiting` needs no alarm: candidates wait until an invigilator admits them.

## Queued work

Work no request triggers has a row in `queued_work` for each organisation and kind, which the transaction that creates the work inserts, so an organisation without work costs one run in 90 days:

```mermaid
flowchart LR
  create["The transaction that creates the work<br/>queues its kind, due when the work is"] --> claim
  claim["The worker claims, for 60 s, the row due earliest<br/>among those it has a place for"] --> process["Process it in transactions of its organisation"]
  process -- "some is left" --> again["Due again when the next is,<br/>and no sooner than the interval"] --> claim
  process -- "none is left" --> gone["Delete the row"]
  process -- "failed, or the organisation is suspended" --> back["Held back 15 s, doubled each time in a row, up to 4 minutes"] --> claim
```

| Kind | Work | First due | Interval |
|---|---|---|---|
| `expired_records` | Deletes expired entry tokens, sign-in links, device cookies, staff sessions, idempotency keys, and events, the last 1,000 a transaction. Its row always stays queued | When the first expires, or after the 90 days that an event recorded from now on is kept | 15 minutes |
| `previews` | Removes what the kernel holds for a [preview](platform-api/item-bank.md#previewing-content) | When it is ended, or 23 hours after it began | 1 minute |
| `erasures` | Asks the kernel for an [erasure](#erasing-a-candidate) again | 1 minute after it began, and then after as long as has passed since | 1 minute |
| `closes` | Ends the admission of an examination, and closes it once no attempt is open | 10 seconds after `closes_at`, and when an attempt completes after it | 15 seconds |
| `publications` | Deletes the deliveries that no examination names | 25 hours after the publication | 15 seconds |
| `unconfirmed_records` | Moves into the audit trail what was [asked of the kernel](#requests-to-the-kernel) and whose outcome is not known | 2 minutes after it was asked | 15 seconds |
| `cohort_scores` | Computes the [cohort scores](platform-api/results.md#cohort-scores) of an examination, once no response of it awaits a mark, and writes each its results do not hold | At the close, the settlement of its last response, the end of a rescoring, a corrected score, a change of its cohort scores after the close, and a request | 15 seconds |
| `reports` | Checks the [score reports](platform-api/results.md#score-reports) of each entry queued against its results: issues those due, and withdraws those whose values changed, 100 entries a transaction | At a release, a result's completion, finalisation, or revision, a choice, a name given by an import, a withdrawal, a termination the kernel refused, and a change of the examination's title, outcomes read, or `score_reports` | 15 seconds |
| `ranks` | Computes the [ranks](platform-api/results.md#rank) of each examination in which something they depend on changed | At a change, and no sooner than 15 seconds after the last computation | 15 seconds |
| `photos` | Erases each [photo](platform-api/candidates.md#photos) whose retention has passed since the later of its storage and the close of its record's last examination, the first 1,000 a transaction; a draft counts as closed at its `closes_at`. A photo whose record has a published examination is looked at again after the retention from then, and one whose entry or draft is deleted, or whose draft is changed, at once | When the first may be due: the retention after its storage, or after it was last looked at | 15 minutes |
| `releases` | Releases the results kept without a [choice](platform-api/results.md#cancelling-a-result) by the close of an examination whose results are released at completion, once the kernel has given its delivery the review policy of a first release | At the close | 15 seconds |
| `deletions` | Deletes the closed examinations whose [retention](platform-api/examinations.md#retention-of-closed-examinations) has passed, the first 10 closed, and settles the deletions [asked of the kernel](#requests-to-the-kernel) | When the first retention passes, as each close and each change of the retention finds it; 2 minutes after a request | 15 seconds |
| `closes`, `ends`, `interventions`, `rescorings`, `marks`, `corrections`, `content_deletions` | Settles what was [asked of the kernel](#requests-to-the-kernel) | 2 minutes after it was asked | 15 seconds; 1 minute for content |

The worker of an instance processes up to three rows at once: two of any kind, and a third of `closes`, `ends`, `interventions`, or `ranks` alone. Of one organisation it processes at most one row of these four kinds and one of the others. So work that runs long, of the same organisation or of others, delays no close and no rank beyond the 15 seconds the worker waits between looks; only closes that run long themselves, in every place, make another wait.

A row whose instance stops is claimed again by any other, so each kind is written to be repeated. Processing that has not ended after 50 seconds is cut off as a failure, before the claim ends: a database server that is gone without closing its connections holds the worker, and each follower, up for that long. The worker locks the row before it looks for what is left, which waits for the transactions that found it queued, so no work is left without a row.

## Locks

Two transactions that change the same rows wait for each other, and the database ends one of two that each hold what the other waits for. A transaction therefore locks in this order what it changes, and rows of one kind in the order of their identifiers:

| Order | What | Locked by, among others |
|---|---|---|
| 1 | The examination | Its change, its close, a release |
| 2 | The entry | A move, a withdrawal, the [follower](#following-the-kernel) for each result its events name, an erasure |
| 3 | The attempt of the entry | Its completion, a candidate's choice |
| 4 | The response to mark | A mark, a correction |
| 5 | The report keys | A revocation, and the queue as it issues reports |
| 6 | The score reports | The same |
| 7 | The queued checks of reports | Each change of a result or a name |
| 8 | The ranks of the examination | Each change of what they depend on, beside other such changes, and their computation, alone |
| 9 | The organisation | A close, beside other closes, and a change of a retention, alone |

The transaction that checks the scope of a reading takes no lock. It only reads, and each of its statements sees the database as the first one did, so that what they read is of one moment. What a reading asks the kernel, and what it reads after that, is of a later one.

## Erasing a candidate

The record goes at once, with every row that refers to it. The kernel's data follows:

```mermaid
sequenceDiagram
  participant staff as Staff member
  participant platform as Assessment platform
  participant kernel as Kernel
  staff->>platform: DELETE /v1/candidate-records/{record}
  platform->>platform: delete the record, keep its candidate identifier in erasures
  platform->>kernel: POST /v1/erasures, at once and then from the queue
  platform-->>staff: 202
  platform->>kernel: POST /v1/erasures, 2 minutes after the deletion or later
  kernel-->>platform: candidate.removed, naming that erasure
  platform->>platform: delete the candidate identifier, record candidate.erased
```

The second request covers an attempt that a start under way at the deletion started after the first; only its removal completes the erasure.

A candidate record that the retention of closed examinations leaves without an entry and in no group is erased in the same way, by the transaction that deletes its last examination; the queue alone asks the kernel, for at most 1,000 erasures at a time.

## Audit records and events

Every change to an organisation's data writes its audit record and its events in its own transaction, and a change that fails, or changes nothing, leaves none. Those whose outcome the platform may never learn are recorded before the kernel is asked, and [enter the trail](#requests-to-the-kernel) when it does not. A request that changes data runs to its end though its client leaves once the platform has begun it; one whose connection closes before then may never begin.

| Subject | Audit record | Event |
|---|---|---|
| Organisation, by a command | `organization.create`, `organization.rename`, `organization.replace_credential`, `organization.rotate_report_key`, `organization.revoke_report_key` | |
| Staff member, by an administrator or a command | `staff.create`, `staff.update`, `staff.change_email_address`, `staff.reset`, `staff.deactivate`, `staff.activate`, `staff.remove_name` | |
| Staff member, by themselves | `staff.sign_in`, `staff.sign_out`, `staff.set_password`, `staff.change_password`, `staff.start_enrollment`, `staff.enroll`, `staff.set_locale`, `staff.confirm`, and `staff.end_session`, whose resource is the staff session, for each one ended from another | |
| Sign-in, change of one's own password, or [confirmation](platform-api/staff.md#confirming-who-one-is), with a wrong password or code; the first refused in each period of refused [sign-ins](platform-api/staff.md#sign-in) | `staff.sign_in_failed`; `staff.sign_in_refused` | |
| Request without its scope, which is the resource | `access.refused` | |
| Platform credential | `platform_credential.issue`, `platform_credential.revoke` | |
| Package imported | `content.import` | `content.versioned` for each content object |
| Test assembled, revised, or made from a template | `content.assemble` | `content.versioned` |
| Question, passage, or question set written, or questions of a test exchanged | `content.write` | `content.versioned` |
| Any of these asked for, its outcome not known | `content.import_unconfirmed`, `content.assemble_unconfirmed`, `content.write_unconfirmed`, `content.classify_unconfirmed`, with the time it was asked for; the resource is the content object that is to have another version, the item whose topic changes, or the organisation | |
| Content version exported | `content.export` for each | |
| Question or passage of the item bank read, in its document, in a result, to mark a response, or in a preview | `content.read`, which stands an hour for that version and that actor | |
| Topic of an item stated, changed, or removed | `content.classify` | |
| Content object deleted | `content.delete` | `content.deleted` |
| Preview | `preview.start`, `preview.end` | |
| Candidate record | `candidate.create`, `candidate.update` | `candidate.created`, `candidate.changed` |
| Candidate's photo stored, removed | `candidate.store_photo`, `candidate.remove_photo` | |
| Photos of the organisation's candidates turned on or off, or their retention changed | `organization.set_photo_retention` | |
| Retention of closed examinations given, changed, or taken away | `organization.set_examination_retention` | |
| Candidate record erased, by a request or with the last examination a retention deletes | `candidate.erase`; `candidate.expire` | `candidate.erased`, once the kernel has removed the data |
| Group | `group.create`, `group.update`, `group.delete`, `group.add_members`, `group.remove_members` | |
| Examination | `examination.create`, `examination.update`, `examination.delete` | `examination.created`, `examination.changed`, `examination.deleted` |
| Closed examination deleted once its retention has passed | `examination.expire` | `examination.deleted` |
| Examination published | `examination.publish` | `examination.published`, with the delivery |
| Examination closed | `examination.close`, when a request asked for it | `examination.closed`, and `entry.refused` or `entry.completed` for each entry that waits, or is admitted with no open attempt |
| End of admission | | `entry.refused` for each entry that waits, or is admitted, with no open attempt |
| Examination rescored | `examination.rescore`, when the kernel accepts it | `examination.rescored`, when it has ended |
| Cohort scores computed again on request | `examination.compute_cohort_scores` | |
| Access codes disclosed, or one replaced | `examination.disclose_access_codes`, `entry.replace_access_code` | |
| Start code released, the first time or after the loss of the key | `examination.release_start_code` | |
| Quit password of Safe Exam Browser disclosed | `examination.disclose_quit_password` | |
| Photo of an entry's candidate returned | `entry.view_photo` | |
| Candidates entered | `entry.add` | `entry.added` for each |
| Access code accepted | | `entry.waiting`, or `entry.admitted` where the examination [admits automatically](platform-api/admission.md#automatic-admission) |
| Waiting entry admitted, refused | `entry.admit`, `entry.refuse` | `entry.admitted`, with the open attempt it goes on with, if any; `entry.refused` |
| Attempt started by the candidate | | `attempt.started`, with the attempt, once however often the start is repeated |
| Entry of a draft deleted | `entry.delete` | `entry.deleted` |
| Entry withdrawn, reinstated | `entry.withdraw`, `entry.reinstate` | `entry.withdrawn`, `entry.reinstated` |
| Entry moved to another examination | `entry.move` | `entry.withdrawn`, and `entry.added` for the entry added |
| Report of an examination signed | `examination.sign_report` | |
| Context values, additional seconds, or room of an entry changed | `entry.update` | |
| Attempt | `attempt.suspend`, `attempt.resume`, `attempt.grant_time` | `attempt.suspended`, `attempt.resumed`, `attempt.time_granted` |
| Attempt terminated | `attempt.terminate` | `entry.completed`, as for any attempt completed |
| Attempt completed | | `entry.completed`, and `response.created` for each response to mark |
| Incident | `incident.record` | `incident.recorded` |
| Response | `response.take`, `response.return` | |
| Mark | `mark.record` | `response.settled` or `response.awaiting_adjudication`, when it leads to either |
| Score corrected | `score.correct` | `score.corrected` |
| Outcome a CAT engine left out given | `outcome.supply`; `outcome.supply_unconfirmed`, with the time it was asked for, when what came of it is not known | |
| Result final, as at the last score of its responses | | `result.finalized` |
| Results | `results.release`, `examination.export_results` | `results.released`, with the entries |
| Result released at completion | | `results.released`, with the entry |
| Result cancelled by its candidate | | `result.cancelled`, with the entry and the attempt |

The actor is the staff member or the platform credential of the request, `operator` for a command, the administrator who last set the retention for what it deletes, `assessment_platform` for what else no request asked for, and `candidate` for an access code, a start, and a choice of a result. Nothing changes a record or an event. A record goes with its organisation, and an event after [90 days](platform-api/events.md#how-long-events-are-kept). An event's position is encrypted under the organisation's `event_key`, so that it shows nothing of how many events others record.

## Organisation isolation

Every row of an organisation's data carries its identifier, and every transaction takes one of two roles, so that a statement that forgets its organisation reads nothing of another:

| Role | Reads and writes |
|---|---|
| `provatia_platform_organization` | The rows of the organisation the setting `provatia_platform.organization` names, which row-level security compares; without it, none |
| `provatia_platform_directory` | What a request looks up before its organisation is known: the organisation directory, the organisation of an email address, of an access code's digest, of a score board, and of a score report's number; and the due rows of the queue |

A third, `provatia_platform_metrics`, owns the function that counts the entries waiting over every organisation; no transaction takes it. Roles belong to the PostgreSQL cluster, so the platform's databases on one cluster share them.

## Passwords and two-step verification

| Secret | Stored |
|---|---|
| A password | As an Argon2id hash of 19 MiB, 2 iterations, and 1 degree of parallelism |
| A two-step verification secret, an access code, an API credential, the secret of a start code, a quit password of Safe Exam Browser, the private part of a report key | Sealed under `PROVATIA_PLATFORM_SECRET_KEY`, for its owner alone |
| A staff session, a device cookie, a sign-in link, a platform credential, an entry token | As the SHA-256 digest of 32 random bytes |

A password is counted, compared, and hashed in Unicode Normalization Form C, as NIST SP 800-63B-4 asks in section 3.1.1.2, so that an `é` typed on another keyboard is the same letter. It is refused, without regard to case, when it is one of [the commonly used](../crates/provatia-platform/src/staff/common-passwords.txt), whose source and licence [Dependencies](dependencies.md) records, or when it is made of nothing but digits, marks, and names: Provatia, the organisation's name, and the staff member's display name and email address. In the organisation Northfield, `northfield-ani-2027` is refused and `northfield kucing oranye` is not.

## Growth

"Constant" is as many for one element as for a hundred. The test modules `growth` count each row, and `plans` shows that each query reads what it returns through an index. A candidate's request checks its entry token in the transaction that does its work, and a request that asks the kernel reads the organisation's API credential in a transaction it reads in, that of its authorisation where it reads nothing else; one that needs only a test's description the instance keeps does not read it.

| Request | Statements | Requests to the kernel |
|---|---|---|
| Any, before its own | 5, which authenticate it and read its scopes | None |
| A page of a list, members added to a group, candidate records or staff members imported, what there is to mark | Constant | None |
| Candidate records entered | Constant. One counts the entries of a draft against the [most it may have](platform-api/examinations.md#entries), in 8 ms at 100,000 entries, and in 40 while the table's last vacuum is before them | None |
| A publication | Constant | 1 |
| A change of an entry's settings, or of an examination's context or test | Constant | 1 for the test version's description, the first time an instance reads it, which it keeps |
| An examination read alone | Constant | 1 for the test version's description, the first time an instance reads it, which it keeps |
| An observation of an examination, or its counts | Constant | Its open attempts, 100 a request, for all the observations of 2 seconds |
| An access code | Constant | None |
| A candidate's read of their entry | Constant, in one transaction | None |
| A candidate's waiting request for their entry, which the end page of a terminated attempt sends to learn who ended it | Constant as it begins, in one transaction, none while it waits, and as many again each time it is woken and when its wait elapses | None |
| An admission of every waiting entry | Constant | None |
| A release or a read of a start code, and a start that checks one | Constant | None, but the start's own |
| A report of an examination, or a signature of it | Constant, and its rows grow with the entries and what happened | None |
| A move of an entry | Constant | 1 to complete its open attempt, if any |
| A suspension, a resumption, or time for every attempt | As many for each attempt | 1 for each attempt |
| A close | Constant | 1 for each open attempt, and the list of them |
| A page of the tests an examination may offer | Constant | 1, and, the first time a list shows a test version, 1 for its outline, which is kept |
| A page of results of an examination | Constant | 1 for each 100 completed attempts the page shows |
| A page of results of a candidate record | Constant | 1 for each examination the page shows |
| An export of results | Constant | The results of the examination, 100 attempts a request |
| The QTI document of a result | Constant | 1 for the result, and, the first time an instance reads them, 1 for the description of the test and of each item version, and 1 for the document of each item whose response is a list |
| An export of results as QTI documents | Constant | As many for each attempt |
| A candidate's results | Constant | 1 for each 100 of the entry's completed attempts |
| A release | Constant | 1 for each attempt, the first time |
| A page of a score board | Constant, read once in 5 seconds whoever asks | 1 for the 100 completed attempts the page shows, and, the first time, 1 for the test's description |
| A lookup of a score report, a download of one or of its document, or a key set | Constant | None |
| The items of an assembly, or of a question set | Constant | 1 for each item and each question set, once |
| A page of the item bank, by kind and topic too, or of the topics | Constant | 1 |
| The tests and examinations that hold a content object | Constant, however many they are | 1 |
| A question or a passage read | Constant | 1 for its document, 1 for its version, and, of a question about a passage, 1 for the passage |
| A question or a passage created | Constant | 1 for its root where it brings none, 1 for its document, 1 for the module where it is spoken, and 1 for the passage it is about |
| A question or a passage changed | Constant | 2 to read what it replaces, 1 for its document, and 1 for the module where it is spoken |
| A file of a question stored, or read | Constant | 1, and 1 more for a root where it is the first |
| A question set created or changed | Constant | 1 for the root of its items, 1 for each version of an item whose description is not kept, and 1 for its document |
| The questions of a test, read to exchange them | Constant | 1 for the test, 1 for its document, and, the first time an instance reads them, 1 for the test's description and 1 for that of each item version |
| Questions of a test exchanged | Constant | As the read of the test and its document, 1 for the root, 1 for the test, 2 to answer with its latest version, and, the first time an instance reads them, 1 for the description of the version exchanged from and 1 for that of each item version exchanged |
| A test assembled, revised, or made from a template | Constant | 1 for the root, 1 for the test, 2 to answer with its latest version, 1 for each item version whose description the instance does not keep, and, where candidates read the score of each topic, 1 for each item; for one made from a template that has a page of instructions, 1 to find the page, and 2 to store it for the organisation's first |

| Work | Statements | Requests to the kernel |
|---|---|---|
| An instance with nothing to do | Constant, however many organisations: their list every 10 seconds, the queue every 15, and the entries waiting every 5 when telemetry is exported; 34 a minute without telemetry, counted with 1 organisation and with 20 | 1 waiting read of up to 55 seconds for each organisation, since each tenant has a log of its own |
| A read of up to 100 events | Constant for each examination it concerns | 2 for each attempt completed, 1 more for each completed before the first release of an examination that releases at completion, 1 for each item that awaits a score, 1 for each page of the activity trail of an attempt completed whose candidate is granted breaks, and 1 for each result finalized or revised whose attempt the read does not complete |
| A queued row | As many for each thing due | As many for each thing due |
| A check of the score reports of up to 100 queued entries | Constant for each examination they enter | 1 for the test's description and 1 for each 100 completed attempts, for each examination |
| A computation of the ranks of an examination | Constant, and they read every attempt of it | None |
| A computation of cohort scores, or of the abilities of one attempt as it is completed or its scores change | Constant | 1 for each page of results, of up to 100 attempts; 1 for the test's description, and 1 for its document where a score names `items_of`; and 1 for each attempt written to, or for each 100 scores of one |

## Memory

The memory of an instance adds up from its bounds:

| For | Memory |
|---|---|
| The process, with nothing to do | 20 MiB |
| Its caches of what the kernel describes | 20 MiB |
| Its pages of score boards, each kept for 5 seconds | 16 MiB |
| Candidates who wait for a change | 52 kB each, of which the HTTP library's two buffers are two fifths: 496 MiB for 10,000 |
| Passwords being hashed | 19 MiB for each CPU |
| The fonts of score reports, read as it starts | 10 MiB |
| Documents of score reports being written | 0.7 MiB for each CPU, measured for a report in three scripts |
| Packages being imported, and files of questions and photos being stored | 128 MiB |
| The picture being made, of a question or of a candidate | 150 MiB, measured with three of the most pixels taken sent at once, of which an instance makes one at a time; a decoder holds 96 MiB at most |
| Results being read with their responses | [64 MiB](#limits) together, as the kernel sends them |
| **An instance with 2 CPUs, 10,000 waiting, an import, a picture, and the most of results** | **944 MiB** |

A list of results, an export, and a completion pass over the responses as they arrive, and hold none; an export of the table reads and writes 100 entries at a time, and holds of the others an identifier, the release, and whether each is withdrawn, and where the examination ranks, the rank and which attempts are terminated or cancelled. Give its container 1 GiB, as `local-services/installation.yaml` does: the result of one attempt, shown with its responses, is held twice besides, as values and as the answer. Exported packages, and the files of candidates, are [passed on](#limits) and add nothing.

The process of the release image took at most, in a container of 1 GiB with 2 CPUs, one step after the other:

| At work | At most | After it |
|---|---|---|
| Nothing | 19 MiB | 13 MiB |
| 10,000 waiting candidates, who stay for the steps below | 516 MiB | 495 MiB |
| 50 sign-ins at once | 535 MiB | 496 MiB |
| The import of a package of 126 MiB | 623 MiB | 497 MiB |
| Four exports of 128 MiB at once, to clients that read slowly | 509 MiB | 492 MiB |

Eight pages at once, each of 20 results with 55 MiB of essays, took 15 MiB more than an instance with nothing to do.

## Sources

| Document | For |
|---|---|
| [NIST SP 800-63B-4](https://pages.nist.gov/800-63-4/sp800-63b.html) | Password length, normalisation, and blocklist, the bound on failed sign-ins, session lifetimes |
| [OWASP Password Storage](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html) | The parameters of Argon2id |
| [OWASP Session Management](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html) | The cookies |
| [RFC 4226](https://www.rfc-editor.org/rfc/rfc4226), [RFC 6238](https://www.rfc-editor.org/rfc/rfc6238), [Key Uri Format](https://github.com/google/google-authenticator/wiki/Key-Uri-Format) | One-time passwords, and their QR code |
| [RFC 5321](https://www.rfc-editor.org/rfc/rfc5321), section 4.5.3.1.3 | The length of an email address |

## Files of candidates

A question may ask for a file, such as a document or a drawing, which the [kernel](kernel.md#object-store) stores and a marker or a reviewer downloads. **Nothing scans it for viruses or other harmful code**, neither the kernel nor the platform:

| Whoever | Meets |
|---|---|
| The candidate's and the staff's browsers | No risk of running it: it is only ever a download, and a recording is played, not run |
| A marker or a reviewer who saves the file and opens it with another program, such as a word processor | What the file holds, as with an attachment of a stranger's email |

An operator who needs the files scanned does it in one of two places:

| Place | What it catches | What to know |
|---|---|---|
| The computers of the staff who mark and review | A file as it is saved or opened | The malware protection of the computer does it, with nothing to set up at the platform |
| The object store, on each new object under `tenants/<tenant>/attempts/<attempt>/files/` | A file before anybody downloads it, when the scan is faster than the marker | The scanner may delete an object and never changes one. The response keeps naming a file so deleted, its download then fails without a reason, and the kernel logs `object store error` |

## Limits

The bounds that no spec states.

| Limit | Value |
|---|---|
| A waiting request for an entry's state, and the kernel's waiting reads | 55 seconds, 5 less than the 60 after which a proxy closes an idle connection by default |
| A request to the kernel | 10 seconds to connect and 30 seconds in all, beyond the wait of a waiting read, and for a package or a file 30 seconds for its head; then the request it serves is answered with 503 and `kernel_unavailable` |
| Repeats of a request the kernel answers with 503 | A read, the start of an attempt, the issue of a candidate session token, and a request with an idempotency key, after the answer's `Retry-After` and a pause of up to 1 second, doubling to 8, while the repeat begins within 30 seconds of the first request |
| Requests to the kernel that one request, or one queued row, makes at once | 8, a quarter of the connections a kernel instance holds to its database by default |
| The result of one attempt with its responses, or an item of it | 64 MiB; a longer one is not shown, nor written with its items as a QTI document, at which an export of such documents ends early, while its scores are read, listed, and exported from an answer of up to 1 GiB, of which the responses are passed over |
| The answer to an import, and a description of content | 151 MB and 300 MB, more than the kernel writes for the 65,535 files of a package and a document of 100 MB |
| Answers of the kernel of more than 1 MiB that an instance holds while it reads them | 64 MiB together; another waits for room within the 30 seconds of its request |
| Descriptions of content, and the numbers of the items of tests, that an instance keeps | 16 MiB, and 4 MiB |
| Connections an instance holds to its database | 10 in its pool, one to listen for notifications, and one to send them |
| A connection, a lock, a statement | 10, 10, and 30 seconds; then the request fails and may be repeated |
| A request that holds a transaction and hears nothing, its database server gone without closing the connection | 50 seconds, more than a lock and a statement may take; then it is answered with 503 and `temporarily_unavailable`, its transaction rolled back. The server ends a transaction whose client is gone after as long |
| A JSON body | 2 MiB, and 30,000 values, as for the [kernel](kernel-api/conventions.md#representation); 16 KiB for signing in, a sign-in link, and the candidate endpoints, an access code and the document of a score report among them, which take one from anybody |
| A connection that lay idle | 500 milliseconds to answer, before another is opened in its place |
| Packages an instance holds while they are imported, and files of questions and photos while they are stored | 128 MiB together, by the length each request declares; one beyond them waits 30 seconds for room, and is then refused with 503, `temporarily_unavailable`, and `Retry-After: 30` |
| Exported packages and candidates' files an instance holds | None: each is sent on as the kernel sends it, for as long as no more than 30 seconds pass between two parts |
| Passwords hashed at once by an instance | One for each CPU; a request waits 10 seconds for its turn, and is then refused with 503, `temporarily_unavailable`, and `Retry-After: 10` |
| Documents of score reports written at once by an instance | One for each CPU, likewise |
| Lists of results, and exports of them, that an instance answers at once | 4, and 2 of one organisation, each until its last byte is taken, likewise ([Readings at once](platform-api/results.md#readings-at-once)) |
| The time zone of a request for a document of a score report | 64 characters, twice the longest name of the time zone database |
| Pictures of questions, and photos of candidates, made at once by an instance | One, since it takes the most memory of all requests; another waits 10 seconds for its turn, as for passwords, and counts meanwhile with the files being stored |
