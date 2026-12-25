# Kernel

How to install, operate, and scale the kernel, the binary `provatia-kernel`. The [API guide](kernel-api/README.md) covers its HTTP API, and `specs/kernel/` states what it must do.

```mermaid
flowchart LR
  clients["Clients, operators, and candidates' browsers"] --> instances["Kernel instances, each serving any request"]
  instances --> main[("main: tenant directory, leases, and tenants")]
  instances --> further[("Further databases, for tenants")]
  instances --> store[("Object store: assets and candidate files")]
  instances --> engines["CAT engines"]
  instances --> collector["OpenTelemetry collector"]
```

An instance keeps no state of an attempt: whatever it caches it can read again.

## Configuration

Every setting is an environment variable. A missing required variable or an invalid value stops the command before it does anything, with exit status 2 and a message naming the variable. A command that refuses what it is given or finds, such as an identifier the kernel does not have, changes nothing and exits with status 2 too; one that fails otherwise, such as at a database that does not answer, with 1.

Every command but `openapi` reads the databases:

| Variable | Required | Value |
|---|---|---|
| `PROVATIA_DATABASE_URL` | Yes | The URL of the database named `main`, of PostgreSQL 17 or later, which holds the tenant directory and may hold tenants. A database on another machine is given with `?sslmode=verify-full`, or with `?sslmode=disable` for plain text inside a private network: the kernel refuses to start, with exit status 2, on a URL that states neither, since the connection would go on unencrypted when the server offers no TLS, and trust any certificate |
| `PROVATIA_DATABASE_URL_<NAME>` | No | The PostgreSQL URL of a further database for tenants: `PROVATIA_DATABASE_URL_EU2` configures `eu2` |

`serve` reads the others too, and `tenant delete` those of the object store, the first four:

| Variable | Required | Value |
|---|---|---|
| `PROVATIA_OBJECT_STORE_URL` | Yes | `file://` and the absolute path of an existing directory, or `s3://` and the name of an existing bucket ([Storage backends](#storage-backends)) |
| `PROVATIA_S3_ENDPOINT` | With a bucket | The base URL of the S3-compatible service, which the kernel addresses with the bucket in the path |
| `PROVATIA_S3_ACCESS_KEY_ID`, `PROVATIA_S3_SECRET_ACCESS_KEY` | With a bucket | The static credential requests to the service are signed with; a credential of a machine or a role is not read |
| `PROVATIA_S3_REGION` | No | The region the requests are signed for; `us-east-1` when unset |
| `PROVATIA_LISTEN_ADDRESS` | No | The address and port of the HTTP API; `0.0.0.0:8080` when unset |
| `PROVATIA_DATABASE_POOL_SIZE` | No | The most connections an instance keeps to each database for requests; `32` when unset |
| `PROVATIA_ASSET_URL_WINDOW` | No | The seconds an asset URL's validity window lasts, from `600`, which leaves the player time to retrieve an item again; `3600` when unset ([Assets](kernel-api/assets.md#validity-and-caching)) |
| `PROVATIA_OPERATOR_CREDENTIAL` | For the [operator endpoints](kernel-api/operator.md) | Their bearer token, of 43 characters or more, as `openssl rand -base64 32` prints; when unset, they refuse every request |
| `PROVATIA_CAT_CREDENTIAL_KEY` | To deliver adaptive sections | The key [CAT engine credentials](#cat-engines) are sealed with: 32 bytes in 64 hexadecimal digits, as `openssl rand -hex 32` prints |
| `PROVATIA_SECOND_CAT_CREDENTIAL_KEY` | For `replace-key` | A second key, whose sealed credentials are read and under which nothing is sealed, while the [key is replaced](#replacing-the-credential-key) |
| `PROVATIA_ALLOW_INSECURE_CAT_ENGINES` | No | `true` lets the kernel call CAT engines over `http` and at internal addresses; `false` when unset |
| `PROVATIA_OTLP_ENDPOINT` | No | The `http://` base URL of an OpenTelemetry collector's OTLP/HTTP receiver; when unset, nothing is exported ([Logs and telemetry](#logs-and-telemetry)) |

Two dependencies read the environment too:

| Dependency | Reads |
|---|---|
| `sqlx`, connecting to a database | What the URL leaves out, from libpq's variables, such as `PGPASSWORD` and `PGSSLROOTCERT`, and from the password file ([`PgConnectOptions`](https://docs.rs/sqlx/latest/sqlx/postgres/struct.PgConnectOptions.html)) |
| `reqwest`, exporting telemetry | `HTTP_PROXY`, `ALL_PROXY`, and `NO_PROXY` ([Proxies](https://docs.rs/reqwest/latest/reqwest/#proxies)) |

## Commands

| Command | Does |
|---|---|
| `serve` | Serves the HTTP API and the [health endpoints](#health), and does the [background work](#background-work); stops before it serves when a database cannot be reached |
| `migrate` | Applies the migrations to every configured database, each in a transaction of its own ([Migrations](../crates/provatia-kernel/migrations/README.md)) |
| `tenant create --name <name> [--database <database>]` | Creates a tenant on a configured database, `main` by default, and prints its identifier |
| `tenant list`, `tenant get --tenant <tenant>` | Prints each tenant, or one, as a JSON object on a line |
| `tenant suspend --tenant <tenant>`, `tenant reinstate --tenant <tenant>` | Suspends a tenant, whose requests every instance then refuses within 5 seconds, or ends its suspension, and prints it |
| `tenant usage --tenant <tenant> --month <month>` | Prints how many attempts of a tenant started in a month, such as `2026-11`, and how many bytes it stores now, as a JSON object ([Reading the use of a tenant](kernel-api/operator.md#reading-the-use-of-a-tenant)) |
| `tenant delete --tenant <tenant> [--even-if-open]` | [Deletes a tenant](#deleting-a-tenant) with everything the kernel holds of it, and logs how much |
| `credential issue --tenant <tenant> --scope <scope>... [--expires-at <time>]` | Issues an API credential, and prints its secret, which is shown only then |
| `credential list --tenant <tenant>`, `credential get --tenant <tenant> --credential <credential>` | Prints each API credential, or one, without its secret, as a JSON object on a line |
| `credential revoke --tenant <tenant> --credential <credential>` | Revokes an API credential, and prints it |
| `replace-key` | Seals every stored CAT engine credential again under the first key, in the place of the second, [while instances serve](#replacing-the-credential-key), and prints how many |
| `openapi` | Prints the OpenAPI description of the HTTP API |
| `--version` | Prints the version of the release |

The commands of tenants and credentials can be repeated. But for `tenant delete`, which has no endpoint, they act as the [operator endpoints](kernel-api/operator.md) of the same names, without the operator credential.

Every command but `openapi` and `migrate` first compares each database's schema version with its own, and exits with status 2 and a message naming both when they do not fit:

| The database | Do |
|---|---|
| Is older | Run `provatia-kernel migrate` |
| Is newer, with a migration that does not declare this kernel compatible | Install the newer release |
| Applied a migration whose text has changed since | Restore the migration, or, in development, create the database anew |

## Installation

The repository's `Dockerfile` builds three release images from the repository's root, the last two once `pnpm build` has written the bundles they hold:

```sh
docker build --target kernel --tag provatia-kernel .
docker build --target lti-tool --tag provatia-lti-tool .
docker build --target platform --tag provatia-platform .
```

Each holds one statically linked executable and the certificate authorities it verifies servers with, runs as the user and group 10001, and reads its configuration from its environment. The kernel's serves by default, on port 8080, and holds the directory `/var/lib/provatia` for a filesystem object store.

`local-services/installation.yaml` installs the kernel with PostgreSQL, the [LTI tool](lti-tool.md#installing), and the [assessment platform](platform.md#installation):

| Service | Connects to PostgreSQL as | Published on | Public URL |
|---|---|---|---|
| `kernel` | `provatia`, with `CREATEROLE` for the roles its migrations create | `127.0.0.1:8080`, or the port `PROVATIA_KERNEL_PORT` names | `PROVATIA_KERNEL_PUBLIC_URL`, which the two others and browsers reach it at |
| `lti-tool` | `provatia_lti`, with `CREATEROLE` | `127.0.0.1:8081`, or `PROVATIA_LTI_PORT` | `PROVATIA_LTI_PUBLIC_URL` |
| `platform` | `provatia_platform`, with `CREATEROLE` | `127.0.0.1:8082`, or `PROVATIA_PLATFORM_PORT` | `PROVATIA_PLATFORM_PUBLIC_URL` |

- Each role owns its database, to which no other role may connect, and none is a superuser.
- No service has a Linux capability, gains a privilege, or writes outside its volumes; the kernel's volume is `objects`, on `/var/lib/provatia`.
- Docker starts a service again that stopped by itself, such as one that reached its memory limit, and each one after the host has started again.
- Compose refuses to start without the four passwords, `PROVATIA_LTI_SECRET_KEY`, `PROVATIA_PLATFORM_SECRET_KEY`, and `PROVATIA_KERNEL_PUBLIC_URL`.

On one machine, no address of the services' network is one the host's browsers reach, so `local-services/installation-host-network.yaml`, given after `installation.yaml`, lets the three share the host's network. PostgreSQL is then published on `127.0.0.1`, at the port `PROVATIA_POSTGRES_PORT` names, or `5434`:

```sh
pnpm install
pnpm build
export PROVATIA_POSTGRES_PASSWORD=$(openssl rand -hex 16)
export PROVATIA_KERNEL_DATABASE_PASSWORD=$(openssl rand -hex 16)
export PROVATIA_LTI_DATABASE_PASSWORD=$(openssl rand -hex 16)
export PROVATIA_PLATFORM_DATABASE_PASSWORD=$(openssl rand -hex 16)
export PROVATIA_LTI_SECRET_KEY=$(openssl rand -base64 32)
export PROVATIA_PLATFORM_SECRET_KEY=$(openssl rand -base64 32)
export PROVATIA_KERNEL_PUBLIC_URL=http://127.0.0.1:8080
installation() {
  docker compose --file local-services/installation.yaml --file local-services/installation-host-network.yaml "$@"
}
installation build
installation up --detach --wait postgres
installation run --rm --no-deps kernel migrate
installation run --rm --no-deps lti-tool migrate
installation run --rm --no-deps platform migrate
installation up --detach
tenant=$(installation run --rm --no-deps kernel tenant create --name "Example School")
installation run --rm --no-deps kernel credential issue --tenant "$tenant" --scope content:read
```

Keep the passwords and the keys where the installation's [secrets are held](data-protection.md#keys-and-secrets): every later `installation` command needs the same ones, and the `openssl` lines, run again, make others, which open neither the databases nor what is sealed in them.

The last command prints an API credential that lists the tenant's content at `http://127.0.0.1:8080/v1/content`, once `http://127.0.0.1:8080/health/ready` answers 200. [Registering a learning platform](lti-tool.md#learning-platforms) continues with the tool.

`pnpm test-installation` installs all three this way, with ports and passwords of its own, and checks that a learner's launch shows the player, that the platform's first administrator can sign in, that the proxy below bounds what it says, that [an upgrade](#an-installation-by-compose) interrupts no attempt, and that [the loss of a database server](#losing-a-machine) loses no acknowledged answer. It needs Docker with host networking and Compose, `pnpm build`, `provatia-test-learning-platform` built by `cargo build`, and Node.js, curl, jq, zip, OpenSSL, and `od`.

### In front of the services

A service holds up to 66 kB for each waiting request ([Capacity](#capacity)) and does not count them by address, so one address could take what an instance keeps for everyone. The proxy that publishes the services counts them:

| Bound, for each client address | Value | Because |
|---|---|---|
| Requests in progress at one service, on whichever connection, beyond which one is answered 429 | 2,000 | The room of 1,000 candidates that `specs/platform/performance` "Admitting an examination room" admits may share its school's address, and each holds one waiting request and makes one more at a time. One address then takes a fifth of the 10,000 waiting candidates an instance is sized for. Raise it for an address known to carry a larger room |
| Lookups of score reports, `GET /v1/reports/`, beyond which one is answered 429 | 1 a second, in bursts of 10 | A person types a number or opens one QR code at a time; a script that tries numbers then needs 2<sup>79</sup> seconds on average to find one of 80 bits ([Score reports](threat-model.md#score-reports)). Chosen, not measured |
| Requests to the assessment platform by which a password is given or set, those of a sign-in, a confirmation of who one is, a change of a password, and a link, beyond which one is answered 429 | 2 a second, 60 at once | Each has a hash computed, one at a time for each CPU, so an address that sends them without end keeps the staff of every organisation from signing in. The staff of a school may share its address as the day begins. Chosen, not measured |

| Not counted | Because |
|---|---|
| Files: `/candidate/`, `/staff/`, `/player/`, and `/v1/assets/` | A page loads about ten at a time, and the proxy, which buffers them, holds them for a slow browser in place of the service |
| Requests of the LTI tool and the assessment platform to the kernel | Each holds a waiting read of the kernel's event log for each learning platform or organisation |

The proxy also takes an answer in as fast as a service writes it, nginx in files of up to 1 GB, and holds it for a client that reads slowly. One that does not would let a few slow clients keep every turn of the [exports of results](platform-api/results.md#readings-at-once), each of which lasts until its last byte is taken.

A bound on connections would not do: over HTTP/2 one connection carries many requests. The player sends a save again after a 429 ([The life of an answer](player.md#the-life-of-an-answer)).

Over plain HTTP the proxy sends on to HTTPS only the pages of the assessment platform, whose address people type, and answers 403 to every API: a client given an `http` address by mistake would otherwise send its secret in the clear with each request, and nobody would learn of it.

The services speak plain HTTP to the proxy, so between machines their network encrypts ([Between the services](data-protection.md#between-the-services)).

`local-services/installation-proxy.yaml` adds such a proxy, nginx, to `installation.yaml`, whose services it leaves unpublished. With the names `kernel`, `lti`, and `exams` of a domain leading to the host, a certificate for all three in `fullchain.pem` and `privkey.pem`, files and not links, of one directory, and the passwords and the key set as above:

```sh
export PROVATIA_DOMAIN=example.org
export PROVATIA_CERTIFICATE_DIRECTORY=/etc/provatia/certificates
export PROVATIA_KERNEL_PUBLIC_URL=https://kernel.$PROVATIA_DOMAIN
export PROVATIA_LTI_PUBLIC_URL=https://lti.$PROVATIA_DOMAIN/
export PROVATIA_PLATFORM_PUBLIC_URL=https://exams.$PROVATIA_DOMAIN/
installation() {
  docker compose --file local-services/installation.yaml --file local-services/installation-proxy.yaml "$@"
}
```

The other commands are those above. `installation exec proxy nginx -s reload` takes up a renewed certificate. While a service does not answer, the proxy shows `installation-proxy/away.html` in its place, in both languages. Docker must show the proxy the address of each client, which rootless Docker does not by default: every client then counts as one. `pnpm test-installation` shows each bound of this proxy hold.

### Clocks

PostgreSQL's clock gives the time of an attempt, of an expiry, and of the kernel's queues, so instances on computers whose clocks differ agree on when an attempt ends, and delete nothing that is still valid. The clock of an instance's own computer still decides:

| Service | What | Off by more than | Then |
|---|---|---|---|
| Kernel | Whether an `ends_at` given for a delivery is in the future | Any time | An end as near as the difference is refused, or one just passed is taken, which ends the delivery at once |
| | Whether an asset URL is [valid](kernel-api/assets.md#validity-and-caching) | The validity window, 10 minutes or more | A URL another instance gave is refused with `grant_expired` |
| | Whether an object that no row names is old enough to remove | About 30 minutes from the object store's | An object just stored is removed before a row names it |
| [Assessment platform](platform.md) | When admission opens and ends | Any time | Candidates enter as much early or late |
| | The period of a [start code](platform-api/admission.md#start-codes), and of the code of a staff member's authenticator | Any time | A right code is refused until the instance's clock reaches its period, and is then taken |
| | How long a row of [queued work](platform.md#queued-work) stays claimed | 10 seconds | Two instances process one row at once, which each kind is written to bear |
| [LTI tool](lti-tool.md) | The times in the messages it signs and checks | 60 seconds | Launches are refused, and a learning platform may refuse the tool's scores |

So keep the computers of the instances on one time, as NTP does. 10 seconds is the smallest difference that has two instances do one another's work.

A list that joins what two servers of PostgreSQL recorded, the kernel's and the assessment platform's, may show it in another order where their clocks differ: the [record of an entry](platform-api/invigilation.md#record-of-an-entry) and the [report of an examination](platform-api/invigilation.md#report-of-an-examination). After a read that returned events, `provatia.platform.event_log.lag` counts from the time the kernel gave the first of them, by the clock of the assessment platform's computer, and is off by the difference until the next read ends, up to 55 seconds later: a clock 65 seconds ahead can raise its [alarm](platform.md#what-to-watch).

## Local start

One command builds and starts the kernel, an example host page, and the assessment platform, with a tenant and the sample test of `content/sample/` delivered:

```sh
pnpm serve-local
```

| Address | Serves until interrupted |
|---|---|
| `http://127.0.0.1:8080` | The kernel, whose log is `target/provatia-kernel.log` |
| `http://127.0.0.1:8081/` | The example host page, `scripts/example-host-page.html`, with the player |
| `http://127.0.0.1:8082/` | The assessment platform, whose log is `target/provatia-platform.log` |

It prints what to open: the page's address, whose query holds the attempt's candidate session token for 12 hours, and the invitation link of the platform's first administrator. It prints the API credential too, which has every scope. Each run creates another tenant, organisation, and administrator.

It needs the [prerequisites](../README.md#prerequisites) of the builds and the [local services](../local-services/README.md), and curl, jq, zip, and `od`. These variables name another place, when set:

| Of | Variables |
|---|---|
| The kernel | `PROVATIA_DATABASE_URL`, `PROVATIA_OBJECT_STORE_URL`, `PROVATIA_LISTEN_ADDRESS` |
| The example host page | `PROVATIA_PAGE_PORT` |
| The assessment platform | `PROVATIA_PLATFORM_DATABASE_URL`, `PROVATIA_PLATFORM_LISTEN_ADDRESS`, and `PROVATIA_PLATFORM_SECRET_KEY`, the key its database was first used with |

`pnpm test-local-start` runs the command on free ports and takes the sample test in Chromium ([End-to-end tests](../tools/end-to-end/README.md#local-start)).

## Health

Two endpoints outside `/v1` take no credential:

| Endpoint | Answers | An orchestrator |
|---|---|---|
| `GET /health/live` | 200 while the process runs | Restarts an instance that does not answer |
| `GET /health/ready` | 200 when every database and the object store answer within 10 seconds and the instance knows which tenants are suspended; otherwise 503, and a warning `a dependency is not reachable` for each that does not answer | Sends requests only to an instance that answers 200 |

## Stopping

`SIGINT` or `SIGTERM` stops `provatia-kernel serve`, within the 30 seconds Kubernetes grants a pod by default:

```mermaid
flowchart LR
  signal["SIGINT or SIGTERM"] --> unready["Readiness answers 503, and no worker claims a row"]
  unready --> delay["Connections are accepted for 5 s more, while proxies learn of it, and each closes with its answer"]
  delay --> waits["Waiting requests return, and a request that arrives within 1 s on an open connection is answered"]
  waits --> progress["Requests in progress finish, within 20 s, that second included; one still running is dropped, which is logged"]
  progress --> release["Workers release the rows they hold, for another instance to claim"]
  release --> telemetry["The remaining telemetry is exported"]
  telemetry --> exit["The process exits"]
```

Docker ends a container 10 s after its signal unless told otherwise, and with it the requests in progress: `local-services/installation.yaml` grants 30 s, and `docker run` does with `--stop-timeout 30`.

## Tenants

The tenant directory on `main` holds each tenant's name, state, and database. An API credential and a candidate session token begin with the tenant's identifier, so a request finds the tenant's database before it reads any of its data, and reads and writes that data there only. A tenant stays on the database it was created on.

Three layers keep tenants apart, and each has tests that fail without it:

| Layer | Keeps apart |
|---|---|
| The credential | A request acts for the tenant that its API credential or candidate session token belongs to, and can name no other |
| The policies | Row-level security, forced on every table that names a tenant, shows a transaction only the rows of the tenant it acts for, so a query without a condition on the tenant answers `not_found` for another's |
| The roles | A transaction takes a role that may do only its work, as `provatia_tenant` for a tenant's data and `provatia_directory` for the directory |

### Deleting a tenant

`provatia-kernel tenant delete --tenant <tenant>` deletes a tenant for good. While a delivery of it is open or an attempt not completed, it refuses, with exit status 2 and how many there are; `--even-if-open` deletes those too.

```mermaid
flowchart LR
  mark["Mark the tenant as deleting, and wait 5 seconds until every instance refuses it"] --> rows["Delete its rows: 10 attempts or deliveries, or 100 rows, a transaction"]
  rows --> objects["Remove its objects"]
  objects --> entry["Replace its entry in the directory by its identifier and the time"]
```

- Read [what the tenant used](kernel-api/operator.md#reading-the-use-of-a-tenant) first, where you bill by it: the deletion takes the events and files it is counted by.
- An interrupted deletion leaves the tenant listed as `deleting`; the same command goes on with it. A tenant already deleted is left as it is, with exit status 0.
- A request that outlasts the deletion may still write an object. The [collection](#collection) removes it, knowing the tenant's identifier as a deleted one's.
- Calls to CAT engines not yet sent are dropped, so an engine is not told that the sections of an open delivery ended. Close the deliveries first, and wait until their attempts are completed.
- A backup taken before holds the tenant still, and one restored brings it back: delete the tenant again.
- A tenant of 5,000 attempts with 200 entries in the trail of each took 14 seconds after the wait.

## Object store

The object store holds what is too large for a row. An object is written before the transaction that names it, at a key no other write uses, and never changes:

| Object | Key |
|---|---|
| An asset's bytes, once for all assets of the tenant that share them | `tenants/<tenant>/objects/<SHA-256 digest>/<object>` |
| An upload, until its digest is known | `tenants/<tenant>/uploads/<upload>` |
| A candidate file | `tenants/<tenant>/attempts/<attempt>/files/<file>` |

### Storage backends

| Backend | Needs |
|---|---|
| A filesystem directory | The same directory mounted by every instance, as a volume the hosts share |
| A bucket of an S3-compatible service | The variables `PROVATIA_S3_*`, whose credential may list the bucket and read, write, and delete its objects, and a lifecycle rule that aborts a multipart upload not completed within 1 day (`AbortIncompleteMultipartUpload`, `DaysAfterInitiation` 1); without it, the bucket keeps the parts of every upload whose instance stopped |

The API behaves the same on both, and the kernel's tests run on each ([Testing](testing.md)). Their S3-compatible service is SeaweedFS; no other was tried.

### Collection

A request that fails after it wrote an object leaves one that no row names, and content once deleted leaves its root, with assets that nothing presents. Once a day, one instance removes both:

```mermaid
flowchart LR
  lease["Take the lease object_store_collection, 24 hours after the last collection ended"] --> roots["Delete each tenant's roots that hold no content and were added to more than 30 days ago"]
  roots --> list["List its objects last written more than 45 minutes ago"]
  list --> check["Look for the row that names each, 1,000 at a time"]
  check --> remove["Remove those that none names, and every upload left"]
```

No object still needed is removed, since a request commits the row that names an object within 15 minutes of starting to write it, or is refused with `temporarily_unavailable`. A tenant whose objects cannot be collected is logged as `the objects of a tenant were not collected`, and the next collection tries again.

## Content delivery network

Asset URLs are the same for every candidate of a delivery within a validity window, and their responses may be cached until the URL expires ([Assets](kernel-api/assets.md#validity-and-caching)). A content delivery network that forwards `/v1/assets/` to the kernel therefore serves the repeats. Nothing else may be cached.

## Upgrades

Instances of two consecutive releases serve the same databases, so attempts stay open during an upgrade:

```mermaid
flowchart LR
  migrate["Run provatia-kernel migrate of the new release, while the old instances serve"] --> start["Start a new instance, and wait until it is ready"]
  start --> stop["Stop an old instance with SIGTERM"]
  stop -- "an old one is left" --> start
  stop -- "none is left" --> done["Every instance runs the new release"]
```

A release whose migrations do not declare the previous one compatible says so ([Migrations](../crates/provatia-kernel/migrations/README.md)): stop every instance, migrate, and start the new ones.

No command undoes a migration, so [back up](#backup) before `migrate`. When an upgrade fails, start instances of the earlier release again: they serve the migrated databases if every new migration declares that release compatible, and otherwise refuse to start, naming the schema's version; then restore the backup.

The kernel is upgraded before the [LTI tool](lti-tool.md#installing) and the [assessment platform](platform.md#installation): a release [adds to its API and takes nothing from it](releasing.md#compatibility), so a client of the earlier release goes on with a newer kernel, while a newer client may ask for what only the newer kernel has.

### An installation by Compose

An [installation](#installation) that [a proxy publishes](#in-front-of-the-services) is upgraded while attempts are open:

```mermaid
flowchart LR
  kernel["Replace the kernel:<br/>candidates go on"] --> stop["Stop the LTI tool and the platform:<br/>attempts go on; launches, entry,<br/>and the staff's pages are away"] --> start["Migrate both, and start them"]
```

[Back up](#backup) first. Then, from a checkout of the new release, with `installation`, the passwords, and the keys as they were:

```sh
pnpm install
pnpm build
installation build
```

The kernel, for which the host needs the 1,830 MB of a second one:

```sh
old=$(installation ps --quiet kernel)
installation run --rm --no-deps kernel migrate &&
  installation up --detach --no-deps --no-recreate --scale kernel=2 kernel &&
  new=$(installation ps --quiet kernel | grep --invert-match "$old") &&
  installation exec --no-TTY proxy curl --silent --fail --output /dev/null \
    --retry 30 --retry-delay 1 --retry-all-errors "http://${new:0:12}:8080/health/ready" &&
  docker stop "$old" && docker rm "$old"
```

The two others, once that has succeeded:

```sh
installation stop lti-tool platform &&
  installation exec --no-TTY postgres pg_dump --username=postgres --format=custom provatia_lti > provatia_lti.dump &&
  installation exec --no-TTY postgres pg_dump --username=postgres --format=custom provatia_platform \
    > provatia_platform.dump &&
  installation run --rm --no-deps lti-tool migrate &&
  installation run --rm --no-deps platform migrate &&
  installation up --detach &&
  installation exec proxy nginx -s reload
```

| What fails | Meanwhile | Do |
|---|---|---|
| `kernel migrate` | The earlier kernel serves | Mend the cause, and give the commands again |
| The new kernel is not ready within 30 seconds | The earlier kernel serves | Read `docker logs "$new"`, then `docker rm --force "$new"` |
| `pg_dump` | Attempts go on | Give `installation start lti-tool platform`, which starts the earlier two again |
| `lti-tool migrate` or `platform migrate` | Attempts go on | Restore both databases, as below, and give `installation start lti-tool platform` |
| The new LTI tool or platform, once started | Attempts go on | Give `installation stop lti-tool platform`, and restore both databases, as below. Both then lack what they recorded since the dump; what to do about it stands under the backup of [the platform](platform.md#backup) and of [the LTI tool](lti-tool.md#backup). Then, in a checkout of the earlier release, give `pnpm install`, `pnpm build`, `installation build lti-tool platform`, and `installation up --detach --no-deps lti-tool platform` |

```sh
for database in provatia_lti provatia_platform; do
  installation exec --no-TTY postgres pg_restore --username=postgres --exit-on-error --clean --create \
    --dbname=postgres < "$database.dump"
done
installation exec --no-TTY postgres psql --username=postgres --dbname=provatia_platform \
  --command="SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq"
```

- A release that changes the image of PostgreSQL or of the proxy starts it again with the last `up`. Answers given in those seconds wait on the candidates' devices.
- On the [host's network](#installation) a second kernel finds its port taken. There, while no examination is held, stop all three services, back up, run the three `migrate`, and give `installation up --detach`.

## Backup

Each database and the object store are backed up with their own tools, the databases first:

```mermaid
flowchart LR
  databases["Back up every database, as of one time"] --> objects["Copy the object store"]
  objects --> restore["Restore the databases and the copy"]
  restore --> check["Start an instance, and read a result"]
```

| What | How |
|---|---|
| A database | `pg_dump --format=custom`, which blocks no request, or [continuous archiving](#setting-up-the-servers) with a base backup, which also restores the moment before a mistake (PostgreSQL documentation, "25.3.5. Recovering Using a Continuous Archive Backup"). A standby is no backup: it repeats a deletion at once |
| The object store | A copy of the directory or the bucket |

- The object store comes second because an object is written before the row that names it: the copy then holds every object the databases name, but for those of attempts removed meanwhile.
- The databases are restored together, since the tenant directory on `main` names tenants whose data the others hold.
- `pg_restore` needs the kernel's roles, which a dump of a database leaves out. On a new server, create them first with `pg_dumpall --roles-only`, or by running `provatia-kernel migrate` on an empty database.
- `--create` restores a database with who may connect to it; one created beforehand lets every role connect.
- The copy of a directory keeps its owner, the user 10001 of the image: an instance reads files of another owner, and stays ready, but answers 500 to every upload.
- Clients may have read events that were recorded after the backup and are gone. Run `SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq` in each restored database before the first instance starts: the events recorded from then on follow every position a client stored, so none is missed.
- What was ended after the backup is back. Before the first instance starts, [delete](#deleting-a-tenant), suspend, and revoke again, with the [commands](#commands), each tenant and API credential that was since; then have each client [erase again](kernel-api/attempts.md#erasing-a-candidate) the candidates it erased since. The kernel's log names the deleted tenants alone, so keep a record of the others apart from the backup.

With `installation` as [above](#installation), and the same passwords and keys, the backup of [an installation](#installation) of all three services is four files:

```sh
for database in provatia provatia_lti provatia_platform; do
  installation exec --no-TTY postgres pg_dump --username=postgres --format=custom "$database" > "$database.dump"
done
installation cp kernel:/var/lib/provatia/. - > objects.tar
```

A new installation, of which only PostgreSQL has started and the three `migrate` have run, takes them before `installation up --detach`:

```sh
for database in provatia provatia_lti provatia_platform; do
  installation exec --no-TTY postgres pg_restore --username=postgres --exit-on-error --clean --create \
    --dbname=postgres < "$database.dump"
done
for database in provatia provatia_platform; do
  installation exec --no-TTY postgres psql --username=postgres --dbname="$database" \
    --command="SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq"
done
installation create kernel
installation cp --archive - kernel:/var/lib/provatia < objects.tar
```

The test `a_restored_backup_serves_the_attempts_it_holds` backs up an installation, restores it, and continues an attempt.

## Losing a machine

[An installation on one machine](#installation) is away until that machine is back, or its [backup](#backup) is restored on another. One that goes on has everything twice, and its databases three times:

```mermaid
flowchart TD
  browsers["Browsers and clients"] --> proxy["Two proxies, and an address that moves between them"]
  proxy --> one["Host 1: kernel, LTI tool, platform"]
  proxy --> two["Host 2: kernel, LTI tool, platform"]
  one --> address["The databases' address, which moves with the primary"]
  two --> address
  one --> objects[("Object store that keeps two copies")]
  two --> objects
  address --> a[("PostgreSQL a, the primary: every database")]
  a -- "each commit" --> b[("PostgreSQL b, a standby")]
  a -- "each commit" --> c[("PostgreSQL c, a standby")]
  a -- "each finished segment" --> archive[("Archive of the write-ahead log")]
```

| Lost | Meanwhile | Needs |
|---|---|---|
| A host of instances | The other serves | Two instances of each service, with the same variables and keys, and a proxy that sends requests only where [readiness](#health) answers 200 |
| A proxy | Nothing is reached until its address has moved to the other | A tool that moves an address, such as keepalived |
| A standby | Nothing changes | A second standby |
| The primary | Nobody saves until an operator has [promoted a standby](#promoting-a-standby). Answers wait on the candidates' devices | [The servers](#setting-up-the-servers) below |
| A machine of the object store | What the store's own guide says | A directory that both hosts mount from storage that outlives a machine, or a bucket of a store that does |

By its own guide ("Failover Master Server", "Replication", "Filer Store Replication"), SeaweedFS needs for this three masters, `-defaultReplication=001` over three machines, and one metadata store that its filers share. That was not tried here.

A provider's balancer, bucket, and managed database with a standby take the place of all this. Ask of the database whether a commit waits for the standby.

### How much is lost with the primary

The operator chooses, and [tells the customers](data-protection.md#what-an-operator-tells-its-customers):

| | Each answer waits for one of two standbys | Nothing waits for the standby |
|---|---|---|
| For | An examination that decides something | Exercises, and tests that can be taken again |
| Servers | 3 | 2 |
| `synchronous_standby_names` | `'ANY 1 (a, b, c)'` | Empty |
| Lost with the primary | No answer that a candidate saw as saved | The answers that the standby lacked: those of the last moment, or of all the time it was away |
| A candidate is told | Nothing | "Look through your answers. One that you gave just before the interruption may be missing" |
| Both, or the one, standby lost | Nobody saves until an operator [stops the waiting](#when-answers-wait-for-a-standby) | Nothing changes |

Do not have answers wait for a single standby: its loss alone then stops the saves of everybody, and within seconds the reading of a question too.

A trial with PostgreSQL 17.12, two instances of each service, and 500 candidates who each saved every 10 seconds, where a script gave the operator's commands at once:

| | The lost machine closed its connections | It fell silent |
|---|---|---|
| One of two standbys lost, with 200 candidates | The longest save took 0.1 s | 0.4 s |
| The primary lost twice, each answer waiting | None of 7,061 answers missing; the longest save took 5.1 s | None of 7,070; 10.1 s |
| The primary lost three times, nothing waiting | None of 10,024 answers missing; the longest save took 1.7 s | None of 9,935; 1.6 s |

- That none is missing in the last row is no promise: the standby was seldom more than 1 ms behind.
- Where answers wait, they also wait for the other standby to follow the promoted one, which took 5 to 11 seconds.
- Add the minutes in which an operator learns of the loss and decides. PostgreSQL promotes no standby by itself.

### Setting up the servers

One server holds every database of the installation, so that a promoted standby has them all as of one moment. In `postgresql.conf` of each of the three:

```ini
max_connections = 200
archive_mode = on
archive_command = 'test ! -f /archive/%f && cp %p /archive/%f'
archive_timeout = 60
restore_command = 'cp /archive/%f %p'
```

- `max_connections` covers the 122 connections of two instances of each service, and the 39 of a third kernel during an [upgrade](#upgrades).
- `/archive` stands for storage that outlives each of the three. A tool that archives into an object store has commands of its own.
- A standby that was away reads from the archive what it missed. A replication slot would have the primary keep it instead, until its disk is full.

The user `postgres` gives the commands on the servers; `address` is the one that moves, and the first server has it. There, let the standbys in:

```sh
psql <<<"CREATE ROLE standby REPLICATION LOGIN PASSWORD '$password'"
echo "host replication standby samenet scram-sha-256" >> "$PGDATA/pg_hba.conf"
pg_ctl reload
```

Each standby begins as a copy, under a `name` of its own. Give this where its data directory is empty, and start the server:

```sh
PGPASSWORD="$password" pg_basebackup --pgdata="$PGDATA" --write-recovery-conf --checkpoint=fast \
  --dbname="host=$address user=standby application_name=$name"
```

Neither command shows the password to the other users of the machine, as an argument would. The copy keeps it in `postgresql.auto.conf`, for the standby.

Once `SELECT application_name, state FROM pg_stat_replication` shows both as `streaming`, have answers wait for one of them. All three get the same line, which then holds whichever is the primary:

```sh
echo "synchronous_standby_names = 'ANY 1 (a, b, c)'" >> "$PGDATA/postgresql.conf"
pg_ctl reload
```

Do not set it with `ALTER SYSTEM`: that overrides this file, and needs a connection when there may be none.

The services name the address in the URLs of their databases, as in `postgres://provatia:<password>@<address>:5432/provatia`.

### Promoting a standby

```mermaid
flowchart LR
  off["Keep the lost primary off"] --> compare["Ask each standby how much it holds"]
  compare --> promote["Promote the one that holds more"]
  promote --> move["Move the address to it"]
  move --> copy["Later: make the lost machine a standby"]
```

1. Switch the lost primary off, or cut its network. Two primaries would each take answers, and those of one are lost.
2. Ask each standby how much of the log it holds. An answer that waited is on one of the two, so promote the one with the higher position:

   ```sh
   psql --tuples-only --no-align --command="SELECT greatest(pg_last_wal_receive_lsn(), pg_last_wal_replay_lsn())"
   ```

3. Promote it:

   ```sh
   psql --command="SELECT pg_promote()"
   ```

4. Only where nothing waits for a standby, move the positions of the events on, for clients that read events now missing ([Backup](#backup)). Where answers wait nothing is missing, and the command would hang until the other standby follows:

   ```sh
   for database in provatia provatia_platform; do
     psql --dbname="$database" \
       --command="SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq"
   done
   ```

5. Move the address. The instances connect again by themselves, and the other standby follows the new primary. Until a second one is back, answers wait for that one alone.

When the lost machine is back, empty its data directory and make it a standby as above. The servers are alike, so nothing moves back. Then take a new base backup into the archive, which may lack the last segment of the lost primary.

### When answers wait for a standby

With both standbys gone, saves are refused with 503, and after about 10 seconds readiness fails on every instance. It does so when the primary is gone too, but then this has no answer:

```sh
pg_isready --host="$address"
```

Bring a standby back, or stop the waiting on the primary:

```sh
echo "synchronous_standby_names = ''" >> "$PGDATA/postgresql.conf"
pg_ctl reload
```

- This needs no connection to the database. There may be none left, even for a superuser, since each instance of the kernel gives up the connections whose commits wait, and opens about 30 others a minute.
- The answers that waited are then stored, and 200 candidates all saved again within 15 seconds. Until a standby is back and the line is, the loss of the primary loses answers.
- Never end the waiting with `pg_cancel_backend`: PostgreSQL then reports the commit as done, with a warning alone, and a candidate sees an answer as saved that no standby has.

### What to watch on the primary

| Query | Alarm at, because | Do |
|---|---|---|
| `SELECT count(*) FROM pg_stat_replication WHERE state = 'streaming'` | Fewer than the standbys there are, for 1 minute: one more loss stops the saves, or loses answers | Bring the standby back |
| `SELECT max(flush_lag) FROM pg_stat_replication` | Above 1 second for 1 minute, where nothing waits: as much is lost with the primary | Look at the network to the standby, and at its disk |
| `SELECT last_failed_time > coalesce(last_archived_time, '-infinity') FROM pg_stat_archiver` | True for 5 minutes. The primary keeps what is not archived, and stops once its disk is full | Make room in the archive, or mend its command |

## Scaling

```mermaid
flowchart LR
  more["More requests"] --> instances["Add kernel instances"]
  instances -- "a database is the limit" --> databases["Add a database, and create new tenants on it"]
```

The instances one database serves are bounded by its `max_connections`, since each holds its pool and up to 7 more connections ([Limits](#limits)). A single tenant that needs more than one database is beyond this design.

### Capacity

Measured in [`performance/baseline.md`](../performance/baseline.md), with instances of 0.5 CPUs and PostgreSQL with 1.5:

| Measured | Value |
|---|---|
| Requests one instance serves within the budgets, each operation alone for 5 minutes | 500 saves, 500 retrievals of an item, 250 moves, 125 submissions, 75 starts, or 25 completions per second |
| Saves two instances serve with one database | 1,000 per second, which took 0.46 of the database's 1.5 CPUs |
| Candidates who start together, on two instances | 9,000 within a minute |
| Candidates who wait on one instance | 10,000 |

Calculated from these, and shown by no run:

| Calculated | Value | If |
|---|---|---|
| A mix of operations on one instance | The sum of each rate divided by its rate above is at most 1, as of 250 saves and 125 moves | Operations do not slow each other |
| Candidates one instance serves | 500 for each second between a candidate's saves: 15,000 when each saves every 30 seconds | Saves are most of what they send |
| 10,000 candidates who start at once on one instance | The last starts after 134 seconds | The rate of a minute holds for longer |
| Saves one database serves | About 3,000 per second | Its work grows in proportion up to its last CPU |

The memory of an instance adds up from its bounds:

| For | Memory |
|---|---|
| The process, serving the budgeted rates | 64 MiB |
| Its [caches](#caches) | 84 MiB |
| Candidates who wait for a change | 66 kB each while they arrive at once, and 55 kB while they wait, 16 KiB of it the HTTP library's two buffers: 630 MiB for 10,000 |
| **An instance of an examination** | **778 MiB** |
| Packages it receives, imports, and exports | 256 MiB |
| The documents of the one package it works on | With that package, 256 MiB |
| The assets of that package, sent to the object store as they are expanded | 64 MiB |
| QTI documents sent alone | 272 MiB: 16 for those that wait for their turn, and 256 for the one being read, with its parts and the documents it refers to |
| The files of the [adaptive sections](#limits) it creates on their CAT engines, and the requests that send them | 150 MiB, measured with 48 MiB of files |
| **An instance that also takes content and creates deliveries** | **1,776 MiB** |

Give the kernel's container 1,830 MiB, as `local-services/installation.yaml` does, and 15 MiB more for each file or asset beyond three that it receives at once: the part being filled, and two being sent. An instance that only delivers needs the 778 MiB, and those of its candidates' files.

Beside these, ending an attempt takes up to 32 MiB when its responses are as long as they [may be](#limits), about half a million words; files are not among them. While every bound above is reached, the 54 MiB left of 1,830 hold one such end. Beside the 907 MiB that the process was measured to take at most, below, they hold 28 at once.

Reading a stored test to deliver it takes about 10 bytes for each byte of its XML: 5 MB for 100 items of 5 kB. Describing it holds one of its items at a time.

These are bounds. The process of the release image took at most, in a container of 1,536 MiB, one step after the other:

| At work | At most | After it |
|---|---|---|
| Nothing | 19 MiB | 13 MiB |
| 10,000 waiting requests, which stay for the steps below | 327 MiB | 317 MiB |
| A package of 4,000 items of 46 kB | 361 MiB | 335 MiB |
| A package of 8,000 items of 46 kB | 385 MiB | 347 MiB |
| A package of 381 kB whose documents take nearly all the memory allowed | 608 MiB | 351 MiB |
| A package of 126 MiB, nearly all of it video | 729 MiB | 353 MiB |
| The last three, another of 126 MiB, and 24 documents at the limits, at once | 907 MiB | 430 MiB |

The process gives most of what it freed back to Linux. While all were at work, a candidate's state was read within 185 ms at most. Its waiting requests took less here than in the reference environment of [`performance/`](../performance/README.md), where the process held 545 MiB while 10,000 waited, and 655 MiB as they arrived: the bound above comes from there.

### Write-ahead log flush

The budgets exclude the time the storage takes to flush PostgreSQL's write-ahead log: the reference environment keeps the log in memory ([Reference environment](../performance/README.md#environments)). With `synchronous_commit` at its default, `on`, a commit waits for the local flush of the write-ahead log to disk (PostgreSQL 17 documentation, "Write Ahead Log", `synchronous_commit`), so on an installation a request that commits a write, such as a start, a save, a move, a submission, or a completion, takes longer than `performance/baseline.md` records by that flush.

An operator measures the flush on the server's storage with `pg_test_fsync`, which reports the average time of a file sync for each `wal_sync_method` (PostgreSQL 17 documentation, "pg_test_fsync"), its test file on the file system that holds `pg_wal`:

```sh
pg_test_fsync --filename="$PGDATA/pg_wal/pg_test_fsync.out"
rm "$PGDATA/pg_wal/pg_test_fsync.out"
```

The time per operation it reports for one 8 kB write with the server's `wal_sync_method`, which `SHOW wal_sync_method` names, is the flush each commit waits for. The 99th percentiles [`performance/baseline.md`](../performance/baseline.md) records for a save and a completion leave most of their budgets for the flush and the rest of the installation's differences from the reference environment.

### Growth

No request of a candidate reads more as its delivery, its tenant, or the installation grows, and none sends more statements in a longer test. The tests of `growth.rs`, `content_growth.rs`, `tenant_growth.rs`, `tenant_usage.rs`, `work_growth.rs`, and `exposure.rs` in `crates/provatia-kernel/tests/kernel/` count both. With `n` the items of the test:

| Request | Rows of the database | Memory and CPU |
|---|---|---|
| Save, play, upload | Those of the item | The item, or the upload's parts in flight |
| Retrieve, move, submit | Those of the items left and reached, and the key of each item from an index; `n` in a test that reads its outcomes before it ends, such as one with a pre-condition | The same |
| Start, complete, review | `n` | `n` |
| Start within an exposure limit | `n`, and the delivery's count of each item, locked until the attempt is stored, so that starts at once are drawn one after another; `exposure.rs` counts it after 1 and 20 attempts | `n` |
| Waiting request | None while it waits | Constant |
| Content list, topics | The page, through an index of the order, the kind, the topic, and the identifiers named; with `title`, `interactions`, or `interactions_except`, those of the kind and the topic in order until the page is full, 1,900 pages for a title that only one of 100,000 holds | The page |
| What refers to a content object | The test versions that pin it, those before the latest included, and the items and sections that refer to it | The page |
| Description of a test | `n`, their documents 256 KiB at a time | What is described of each item, its section documents, and one item |
| Deletion of content that is referenced, which is refused | Those of the deliveries and test versions that reference it, which `detail` counts | The same |
| Import, export | The rows of the package's files | The archive, and the files read or stored at once |
| Rescoring, its request | The completed attempts of the delivery, counted in one index | The content of the test |
| Rescoring, erasure, and deletion of a delivery, in the background | Those of the attempts, 10 at a time | Constant, or the content of the test |
| The count of attempts in progress, every 5 seconds | Those not completed, through an index of them alone | Constant |
| Event lag, every 5 seconds | One index entry for each event a credential has not read, up to 100,000 | Constant |
| Use of a tenant, which its operator asks for | The starts of the month in an index of them alone, and the tenant's assets, documents, and candidate files, none of which the answer holds: a count kept at each start would have all who start at once wait for one row | Constant |
| Deletion of expired records, every 30 minutes | Those that expired, and one event when none did | Constant |

## Waiting requests

A waiting request, of a candidate for the attempt's state or of a client for events, holds no database connection. The instance that commits a change notifies every instance through PostgreSQL, each of which listens on a connection of its own:

```mermaid
stateDiagram-v2
  [*] --> Listening: before the instance serves a request
  Listening --> Replacing: the connection is lost, or does not answer after 15 s without a notification
  Replacing --> Listening: a new connection listens, and every waiting request reads its state again
  Replacing --> Replacing: no connection opens, which is logged
```

A notification lost delays a response until its wait elapses, and loses nothing, since the request then reads the state.

### Event visibility

A transaction may take a later place in the event log and commit before one that took an earlier place. A read therefore stops at the first place that a transaction still open holds:

```mermaid
sequenceDiagram
  participant A as Transaction A
  participant B as Transaction B
  participant R as Read of the log
  A->>A: holds 10, records the event 11
  B->>B: holds 12, records the event 13
  B->>B: commits
  R->>R: the lowest held is 10: returns neither event
  A->>A: commits, and holds nothing
  R->>R: returns 11 and 13
```

The trigger `hold_sequence` takes the number held, as an advisory lock that no other transaction waits for, and the function `provatia_event_horizon` looks for the lowest in `pg_locks`. A transaction that records no event holds none back, whatever else it does on the server. When events stop arriving, this query, run in the tenant's database, names the transaction that holds them:

```sql
SELECT pid, xact_start, state, query FROM pg_locks JOIN pg_stat_activity USING (pid)
WHERE locktype = 'advisory' AND objsubid = 2 AND datname = current_database()
  AND database = datid ORDER BY classid, objid LIMIT 1;
```

### Event positions

A position is the event's number in the sequence of its database, encrypted under a key of the tenant's, so that it counts no other tenant's events. The key is never rotated, since clients store positions. A leaked key reveals those counts alone.

## Background work

Every instance runs each worker on each database, and the three kinds that run once for the installation hold a lease on `main`:

| Work | Listed in | Runs |
|---|---|---|
| Time limits, the openings and closes of scheduled test parts, and the ends of deliveries | `attempt_deadlines`, `delivery_ends` | When each is due |
| Erasures, deletions of deliveries, and rescorings | `bulk_jobs` | Once asked for |
| Calls to CAT engines | `cat_engine_calls` | Once queued, 64 at once |
| [Collection](#collection) of the object store | `leases` | Every day |
| Deletion of expired idempotency keys, candidate session tokens, and [events](kernel-api/events.md#how-long-events-are-kept), 1,000 a transaction | `leases` | 30 minutes after the last deletion ended |
| [Gauges](#logs-and-telemetry) | `leases` | Every 5 seconds |

### What is kept

| Data | Until |
|---|---|
| An attempt, with its responses, its activity trail, and its result | Its candidate is erased, or its delivery deleted |
| An event | 90 days after it was recorded, within 2 hours |
| An idempotency key; a candidate session token | 24 hours after its first use; its expiry; within 1 hour each |
| Content: each version, and the root that holds it with its assets | The content object is deleted; the root and its assets 30 days after the last asset was added, within a day |
| All of a tenant's | The [tenant is deleted](#deleting-a-tenant) |

A client that reads after a position whose next events are deleted is [told so](kernel-api/events.md#how-long-events-are-kept).

Versions replaced by later ones stay, since each can be read, delivered, and exported. What a year of them takes, from the size of a row with its indexes:

| Each | Takes | At this rate | In a year |
|---|---|---|---|
| Version of a document | The document | 100 a day of 20 kB | 0.7 GB |
| Asset imported again unchanged | 0.8 kB, since its bytes are stored once | 1,000 a day | 0.3 GB |
| Asset imported changed | Its bytes | 20 MB of recordings a day | 7 GB |

### Queues

```mermaid
flowchart LR
  claim["Claim the row due first, for 60 s"] --> process["Process it, in transactions of its tenant"]
  process -- succeeded --> done["Delete it, or store when it is due next"]
  process -- failed --> wait["Claim it again after 1 s, then 2, up to 16 s"]
  process -- "the instance stopped" --> ends["Claimed by another instance once the 60 s end"]
  wait --> claim
  ends --> claim
```

- A row may be processed twice, so every step changes nothing when it is repeated.
- A row that fails is logged as `a queued row was not processed`, with the queue, the tenant, the row, its `failures` in a row, and the causes, and is counted by `provatia.queue.failures`. It is tried until it succeeds: end the cause, and the work follows within 16 seconds.
- A database server that is gone without closing its connections holds a worker up for [50 seconds](#limits), after which it claims and processes on a new one.

### Deadlines

A request about one attempt or one delivery applies a time limit or a delivery's end that has passed before it does anything else, so none finds the attempt in progress after it. The worker applies it for a candidate who sends nothing, at most a second late and the time processing takes; until then, a list of attempts shows the attempt as it was, and a start returns it. A list that completed them itself would take about 9 ms more for each, close to a second a page after an examination, while the worker completed 3,001 in 4.8 seconds ([baseline](../performance/baseline.md)). A waiting request applies one itself that is 5 seconds late, one request at a time on an instance, so that a candidate learns of it whatever became of the worker.

### Bulk jobs

What a request removes is gone from the API at once, and its rows and files are removed by a job:

```mermaid
flowchart LR
  claim["Claim the job queued longest"] --> slice["Remove or rescore its next 10 attempts, and record the last"]
  slice -- "more are left" --> requeue["Queue it behind the others"]
  requeue --> claim
  slice -- "none is left" --> done["Delete the job, and record its event"]
```

Jobs take turns, so a long one holds up no other tenant's. Once an erasure's job ends, the kernel holds nothing derived from the candidate's identifier; the events of the attempts stay for their 90 days, and hold none. A rescoring passes over an attempt whose stored state cannot be used, and counts it as skipped.

## CAT engines

The kernel calls a CAT engine through the CAT 1.0 REST binding, with access tokens from the token endpoint the client names:

```mermaid
sequenceDiagram
  participant A as Attempt
  participant Q as cat_engine_calls
  participant W as Worker
  participant E as CAT engine
  A->>Q: queue the call, as the section is entered or a stage is exhausted
  W->>Q: claim the call
  W->>E: Create Session, or Submit Results
  E-->>W: the next stage
  W->>A: add the stage's items, and end the call
```

| When | The kernel |
|---|---|
| A call fails, or answers what the section cannot take | Logs a `warning`, and sends it again after 1 second, then twice the last wait, up to 30 seconds; the attempt waits, and its time stands still |
| It still fails 10 minutes after the first failure | Ends the section with the items presented, reports it in the result, and goes on with the test |
| An engine does not answer | Holds at most 8 calls to it, so that no call to another engine waits |
| An ending call fails for 10 minutes | Logs an `error` naming the engine and the call; nothing else changes |
| The credentials do not open, since the key is missing or another | Logs the queue's failure, and tries until the key is back |

`PROVATIA_CAT_CREDENTIAL_KEY` seals the credentials a client gives for an engine, with AES-256-GCM.

The outcome variables an engine returns join those of the test and of the items its section has presented, and the attempt's result holds them, declared or not. The test and an item declare one they read `externalMachine`, by the identifier the engine gives it: `variable-identifier-ref` maps no name. What the kernel reports to an engine is the results of the items the section has presented, the minimum of the CAT 1.0 implementation guide, section 4.3.1, and not the results of the whole test that the guide recommends beside it.

The kernel calls an engine only over `https` and at public addresses, checked again as each connection is made, and follows no redirect and no proxy. `PROVATIA_ALLOW_INSECURE_CAT_ENGINES` lifts the first two, which a warning at the start says.

### Replacing the credential key

A key that too many people have read, or that is due for a change, is replaced while candidates go on with adaptive sections. Each step waits until the one before has reached every instance:

| Step | `PROVATIA_CAT_CREDENTIAL_KEY` | `PROVATIA_SECOND_CAT_CREDENTIAL_KEY` | Instances |
|---|---|---|---|
| 1. Start each instance anew | The old key | The new key | Seal under the old, read both |
| 2. Start each instance anew | The new key | The old key | Seal under the new, read both |
| 3. Run `provatia-kernel replace-key` | The new key | The old key | Go on serving |
| 4. Start each instance anew | The new key | Unset | Read the new alone |

`replace-key` seals again 100 credentials a transaction, those of the deliveries before those of the queued calls, and passes over a row that a request holds until it comes back to it. Between the two it waits for each transaction that has read a delivery's credentials, so a running `pg_dump` holds it up. It has ended once it prints `left under the second key: 0`. Interrupted, it is run again and goes on.

Destroy the old key after step 4, but for a copy while a [backup](#backup) from before step 3 is kept.

## Logs and telemetry

The log is one JSON object a line, on standard output:

| Member | Of | Holds |
|---|---|---|
| `time`, `level`, `message` | Every record | RFC 3339 in UTC; `info`, `warning`, or `error`; what happened |
| `version`, `address`, `otlp_endpoint` | `listening`, written once an instance starts, and the settings of the service beside them | The version of the release, the address listened on, and the collector |
| `trace_id`, `span_id` | A record written within a span | Its trace and span |
| `method`, `route`, `status`, `duration_milliseconds` | A request | The method is `_OTHER` for one that HTTP does not define. The route is a template, such as `/v1/items/{item}`, or null for a path that is no endpoint |
| `error` | A request dropped before its response, in place of `status` | `aborted` |
| `code` | A refused request | The [code](kernel-api/conventions.md#errors) of its problem |
| `tenant` | A request once authenticated, and a queued row's failure | The tenant's identifier |
| `actor`, `attempt` | A request once authenticated | The identifier of its API credential, or of the attempt its candidate session token is for |
| `queue`, `row`, `failures` | A queued row's failure | [Queues](#queues) |
| `engine`, `call`, `attempt` | A failed call to a CAT engine | The engine's URL, the call, and the attempt that waits |
| `dependency` | What readiness finds not reachable | `database <name>`, `object store`, or `tenant directory` |

No record, metric, or trace holds a request's path, a secret, a candidate's identifier, responses, comments, files, or PNP document, or content.

With `PROVATIA_OTLP_ENDPOINT` set, the kernel exports traces and metrics over OTLP/HTTP, in protobuf:

| Signal | Name | Attributes |
|---|---|---|
| Span of a request | `<method> <route>` | `http.request.method`, `url.scheme`, `http.route`, `http.response.status_code` or `error.type`, `provatia.tenant`, `provatia.attempt` |
| Span of a database transaction | `transaction` | `db.system.name`, `db.namespace`, `provatia.db.role`, `provatia.db.outcome`, `provatia.tenant` |
| Histogram of requests, in seconds | `http.server.request.duration` | Those of the span but for the tenant and the attempt |
| Histogram of transactions, in seconds | `provatia.db.transaction.duration` | `db.namespace`, `provatia.db.role`, `provatia.db.outcome` |
| Counter of test versions read into the cache | `provatia.test_content.builds` | None |
| Counter of failures of queued rows | `provatia.queue.failures` | `provatia.queue` |
| Gauge of attempts in progress | `provatia.attempts.in_progress` | `db.client.connection.pool.name`, `db.namespace` |
| Gauge of attempts whose time limit has passed and is not applied | `provatia.attempts.overdue` | The same |
| Gauges of calls to CAT engines queued, and of their failures in a row | `provatia.cat_engine.calls.pending`, `provatia.cat_engine.calls.failed` | The same |
| Gauge of the share of an instance's connections in use, from 0 to 1 | `provatia.db.client.connection.utilization` | The same |
| Gauge of the events behind which a tenant's slowest reader is, up to 100,000 | `provatia.events.lag` | `provatia.tenant` |

- `db.client.connection.pool.name` is the database's configured name, such as `main`.
- One instance reads the gauges for the installation, but for the connections, which each reports of its own.
- A request's span continues the trace its `traceparent` header names, and a call to a CAT engine carries it on. The client's sampled flag decides whether the spans are recorded.
- The collector forwards what it receives with the authentication its backends need; the kernel sends it plain HTTP. `OTEL_EXPORTER_OTLP_ENDPOINT` is ignored, and the SDK's other variables apply, such as `OTEL_METRIC_EXPORT_INTERVAL`.

### What to watch

Thresholds to begin with, for the installation to adjust to what it sees:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `http.server.request.duration`, the count with a status of 500 or more | Candidates and clients are refused | Any in each of 5 minutes. The [budgets](../performance/README.md#checks) are met with none | Read the `code` and the errors in the log: `temporarily_unavailable` is the database or a [limit](#limits), `internal_error` a fault or the object store |
| `provatia.attempts.overdue` | The deadline worker fails, or a database is slow | Above 0 for 3 minutes, in which an instance completes the 4,500 attempts of its budget | Read the log for `a queued row was not processed` and `a deadline is still due` |
| `provatia.queue.failures` | Work in the background fails | An increase in each of 5 minutes. A failed row is tried again within 16 seconds, so a passing cause is over by then | End the cause that the log names; the work follows by itself ([Queues](#queues)) |
| `provatia.cat_engine.calls.failed` | An engine does not answer, or refuses, and `provatia.cat_engine.calls.pending` grows with it | Above 0 for 2 minutes. After 10 the adaptive section ends with the items presented | Read the warnings that name the engine, and call whoever runs it |
| `provatia.db.client.connection.utilization` | The database is the limit | Above 0.9 for 1 minute. At 1 a request waits for a connection, and is refused after 10 seconds | See [Scaling](#scaling) |
| `provatia.events.lag` of a tenant | Its reader stopped, or a transaction of the kernel that recorded an event stays open | Above 0 and never lower for 5 minutes. The assessment platform and the LTI tool read again within a minute of a failure | Look at the reader's log, then for the transaction ([Event visibility](#event-visibility)) |
| `provatia.test_content.builds` | The instance serves more tests than its cache holds | Still rising 10 minutes after an examination began, by when each instance has read its test | Route the candidates of one delivery to the same instances |

A gauge that cannot be read reports nothing, so let its alarm sound for a missing value too, but for `provatia.events.lag`, which a tenant nobody reads lacks.

## Caches

Content never changes, so a cached version is never stale:

| Cache | Holds at most |
|---|---|
| Test versions, each with its items as candidates see them | 64 MiB, at 10 bytes for each byte of XML: about 60 tests of 100 items of 1 kB. A larger test is kept in the place of the others, and tests share the items they have in common |
| Stimuli | 16 MiB, counted alike |
| The roots of a test's items, for asset requests | 4 MiB |
| Tenants' asset keys | 4,096 |
| Tenants' databases | Every tenant looked up |
| Identifiers no tenant has | 4,096, for 60 seconds |
| Suspended tenants | All, read again on a notification and every second, each read one round trip on a connection of its own. An instance that could not read them for 5 seconds answers `temporarily_unavailable` until it can, which a database that answers each round trip within a second does not cause |

## Limits

| Connections of an instance | Number |
|---|---|
| To each database, for requests | `PROVATIA_DATABASE_POOL_SIZE`, `32` when unset |
| To each database, for notifications | 2, one that listens and one that sends |
| To `main` | 5 more, for the tenant directory, so that requests never hold up an operator or a suspension |
| To each other database, of the instance that reads the gauges | 1 more |

Two instances with the default pool hold at most 78 connections to `main`, within PostgreSQL's default `max_connections` of 100; the server counts more while commits wait for a [standby that is lost](#when-answers-wait-for-a-standby). A request takes a connection for its transactions alone, so the pool bounds the requests served at once.

| Time | At most | Then |
|---|---|---|
| Waiting for a connection, or for a lock | 10 seconds each | `temporarily_unavailable`, with `Retry-After: 1`; the request can be repeated |
| Waiting for room for a package or a document, or for its turn | 10 seconds each | `temporarily_unavailable`, with `Retry-After: 10` |
| A statement | 30 seconds | The same |
| A request, or work in the background, that holds a connection and hears nothing, the database server gone without closing it | 50 seconds, more than a lock and a statement may take | The request is answered `temporarily_unavailable`; the work fails, and is tried again |
| Receiving a request's head, the wait of an idle connection included | 30 seconds | The connection is closed; a proxy in front keeps its idle connections for less |
| Receiving a JSON body or a QTI document | 1 minute | `malformed_request` |
| Receiving a package or a file | 10 minutes | `malformed_request` |
| Sending an export | 10 minutes | The connection is closed before the length the response states |
| A request to the object store | 10 seconds to connect, 10 minutes in all | `internal_error`, with the cause in the log |
| A call to a CAT engine or its token endpoint | 10 seconds to connect, 30 seconds for the answer | [CAT engines](#cat-engines) |
| An export of telemetry | 10 seconds | It is tried again |

| Size | At most |
|---|---|
| A package, and one an export writes | 128 MiB; its files uncompressed, 100 MB each and 500 MB together |
| Packages an instance works on at once | 1; a further request waits, and an instance holds at most 256 MiB of packages, those it receives and the exports it sends included. An import goes on when its client leaves, and a repeat with the same idempotency key is answered with what it stored |
| The documents of a package, read | 256 MiB of memory less the length of the package, or of the files of an export ([below](#the-memory-of-a-packages-documents)) |
| A QTI document, with what it includes | 100,000 elements and attributes; the largest of the conformance fixtures has 4,602. 2 MiB when it is sent alone |
| QTI documents sent alone that an instance reads at once | 1; a further request waits its turn, and the instance holds at most 16 MiB of those received |
| The parts a document includes or names | 16 MiB, and as much for what the inclusions of one sent alone expand it by |
| The documents a test sent alone refers to, read | 128 MiB of memory, counted as those of a package are; and as much text of sections held again at a further path |
| A candidate file | 20 MB |
| The responses of an attempt together, in JSON | 4 MiB, each value of a list counted as 150 bytes more; what ending it takes is under [Capacity](#capacity) |
| A page of results | 8 MiB, or one result of more |
| An asset | 100 MB |
| Items placed when a root is created, and sections | 1,000 of each |
| Item versions of an export | 100 |
| A file of an adaptive section | 16 MiB |
| The files of adaptive sections that an instance sends CAT engines at once | 48 MiB, those of one section at least; a further section waits, and after 10 seconds its delivery is refused with 503 and `Retry-After` |
| A module resolution file an item names | 1 MiB |
| A path in a package or a root | 1,024 bytes |
| What a QTI document nests, declares, names, and holds, and its patterns | `specs/qti/content-model` "Reader limits", "Length of a name", "Size of a document", "Length of an identifier or a title", "Depth of sections across documents", and "Bounds of a regular expression" |
| Other bodies, their nesting, and the errors listed | [API conventions](kernel-api/conventions.md) |

Connections waiting to be accepted are bounded by the host's `net.core.somaxconn`, up to 4,096. Raise a lower one before an examination's start, since a connection beyond it waits for its client to try again.

#### The memory of a package's documents

Reading a document takes up to 200 times the memory of its text, and a ZIP archive may hold that text in a thousandth of its length. The kernel therefore counts what a document will take before it reads it, at no less than a release build was measured to take:

| Part of a document | Counted | Measured |
|---|---|---|
| An element or an attribute | 1,000 bytes while it is read | 250 to 860 |
| One of the manifest | 500 bytes while it is read | 400 to 430 |
| A test or a section document, which is held until the package is stored | Two thirds of what reading it took | Up to 620 bytes for an element |
| An item or a stimulus, of which the kernel holds its references and variables | 2,000 bytes, and 300 for each reference or variable, with its text | |

A package of a test and 5,000 items of the `qti-examples` corpus, 109 elements and attributes each in the mean, takes:

| The manifest, and the test | Counted for 5,000 items | Items one package may hold |
|---|---|---|
| Without metadata, references with an `identifier` and an `href` | 48 MB | 25,000 |
| Without metadata, references with a category and a weight | 71 MB | 17,000, in two tests |
| With LOM and QTI metadata for each item, and those references | 119 MB | 10,000 |

One test refers to at most 14,000 items with a category and a weight, or 33,000 without, since a document holds at most 100,000 elements and attributes. The largest package of that corpus that validates holds 55 files, and counts 0.8 MB.
