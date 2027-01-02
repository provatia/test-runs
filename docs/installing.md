# Installing

How to install Provatia, from a machine to the first administrator who signs in, on one machine or on several, and every setting of its services. [Operating](operating.md) goes on from there.

```mermaid
flowchart LR
  browsers["Browsers of staff,<br/>candidates, and learners"] --> proxy["Proxy, which ends TLS"]
  proxy --> platform["Assessment platform"]
  proxy --> tool["LTI tool"]
  proxy --> kernel["Kernel"]
  platform --> kernel
  tool --> kernel
  platform --> postgres[("PostgreSQL:<br/>a database for each service")]
  tool --> postgres
  kernel --> postgres
  kernel --> store[("Object store")]
```

| Service | Is for |
|---|---|
| [Kernel](kernel.md), `provatia-kernel` | Every installation: it holds content, attempts, and results |
| [Assessment platform](platform.md), `provatia-platform` | Staff who write questions and hold examinations, and their candidates |
| [LTI tool](lti-tool.md), `provatia-lti-tool` | Learners who come from a learning platform |

## What it needs

| Needs | Because |
|---|---|
| Linux with Docker and Compose, curl, OpenSSL, and a checkout of the release | The images are built from it |
| 2,278 MiB of memory for the kernel, twice that during an [upgrade](operating.md#an-installation-by-compose), and 1 GiB for the assessment platform, beside PostgreSQL and the LTI tool | Each may have 10,000 candidates waiting ([Capacity](kernel.md#capacity), [Memory](platform.md#memory)) |
| A processor for each 1,000 candidates who enter and start within the same minute | Entering and starting take the most of it ([Capacity](kernel.md#capacity)) |
| 5 GB of memory and 6 GB of disk beside these while the images are built, half an hour on 4 processors | The installation compiles the services on the machine, and so does each upgrade, beside those that serve |
| Disk for the databases, for the object store, for 3 GB of PostgreSQL's log, for the last 2 GB of each service's, and for the files that candidates are handing in, up to 20 MB each | A full disk stops PostgreSQL, and with it every save |
| The names `kernel` and `exams` of a domain, with the LTI tool also `lti`, that lead to the machine over IPv4, if only from inside your network, and have no `AAAA` record | Browsers reach it by them, over HTTPS and IPv4 alone. A network that has IPv6 alone translates the address of a name [without such a record](https://www.rfc-editor.org/rfc/rfc6147#section-5.1.1), and meets a closed port at one that has it |
| Ports 80 and 443 taken by no other program, at any address of the machine | The proxy listens there. `install` names a program that does |
| Both open to the Internet, or a [certificate of your own](#the-certificate) | Let's Encrypt issues a certificate for a name that it can ask, and so none for one that leads to the machine only from inside your network |

One machine is away until it is back, or its [backup](operating.md#backup) is restored on another. [Several](#on-several-machines) go on when one is lost.

## On one machine

`installation/installation.sh` installs from the root of the checkout and keeps the installation from then on. Whoever gives its commands may use Docker and write `/etc/provatia`, as root does:

```sh
installation/installation.sh install example.org
```

The argument is the domain. The command obtains a [certificate](#the-certificate), builds the images, which takes 4 processors half an hour, prepares the databases, and starts PostgreSQL, the kernel, the assessment platform, and the [proxy](#in-front-of-the-services) that publishes the two. It has ended well once `https://exams.example.org` answers. When a step before that fails, it says why, and leaves nothing behind but the certificate and the images it has built.

| In `/etc/provatia` | Is |
|---|---|
| `installation.env` | The domain, the URLs, the passwords, and the keys, which the command makes |
| `certificates/` | The certificate, `fullchain.pem`, and its key, `privkey.pem`, with what certbot renews them by |
| `containers/` | What PostgreSQL and the proxy read of the checkout, which `install`, `restore`, and `upgrade` copy there, over what you [changed](#in-front-of-the-services) |
| `compose.yaml` | [Settings](#configuration) that you add |
| `restic.env` | The place and the password of the [copies of the backups](operating.md#a-plan-for-backups), which you choose |
| `backups` | The path of where the last [backup](operating.md#backup) was written |

Its owner alone can open it. Copy all of it to where the installation's [secrets are held](data-protection.md#keys-and-secrets), and again when you have changed something in it: no backup opens without it.

- `installation/compose.yaml` and `installation/compose.proxy.yaml` describe the containers. Each service connects to PostgreSQL as a role of its own, `provatia`, `provatia_platform`, or `provatia_lti`, which owns its database, may create roles, and is no superuser. No other role may connect to that database.
- No container gains a privilege, or writes to the disk but to `postgres`, to the kernel's `objects`, to `proxy`, which holds what is too large for the proxy's memory, and to `/etc/provatia/certificates`. The proxy, whose first process reads the certificate's key as root and gives the others to a user of their own, has the Linux capabilities `CHOWN`, `DAC_READ_SEARCH`, `SETGID`, and `SETUID`, and no other container has any.
- Docker starts a service again that stopped by itself, such as one that reached its memory limit. After the machine or Docker has started again, it starts every service, one that you stopped too.

`installation/installation.sh compose down --volumes` deletes the containers with their logs, the databases, and the object store. The images, `/etc/provatia`, and every backup stay. With `/etc/provatia/installation.env` removed too, `install` begins anew, as after a loss of power half-way. It uses the certificate that is there, since Let's Encrypt issues [five a week](https://letsencrypt.org/docs/rate-limits/#new-certificates-per-exact-set-of-identifiers) for the same names.

To try Provatia on a computer without a domain, [run it locally](../README.md#run-the-whole-system-locally).

`pnpm test-installation` gives the script each of its commands: a learner is launched, an administrator publishes an examination whose candidates go on from a restored backup, the proxy bounds what it says, and neither an upgrade nor the loss of a database server costs an acknowledged answer.

### The certificate

Let's Encrypt issues it, and `install` accepts its [terms](https://letsencrypt.org/repository/) for you. certbot, in a container beside the proxy, asks twice a day whether a new one is due, which it is once two thirds of its time have passed, and the proxy serves the new one within a minute. Each time Let's Encrypt fetches a proof from port 80 of every name, so leave that port open to the Internet. [An alarm](operating.md#what-to-watch) tells of a certificate that was not renewed.

| Where the certificate comes from | Do |
|---|---|
| Another authority that certbot can ask, such as one that your institution runs or has a contract with | Before `install`, write its address and the account that it gave you into `/etc/provatia/certificates/cli.ini`, as `server`, `eab-kid`, and `eab-hmac-key`, which are [certbot's settings](https://eff-certbot.readthedocs.io/en/stable/using.html#configuration-file) |
| You, as where the Internet does not reach the machine | Give `install` the directory with its `fullchain.pem` and `privkey.pem` as a second argument, which copies them to `/etc/provatia/certificates`. Copy each renewed one there in their place. The proxy serves it within a minute, and goes on with the one before while the key beside it is another's |

The services trust the authorities that the machine trusts, and check with them the certificates of the kernel and of a learning platform. Where the authority is your institution's own, have the machine trust it before `install`: on Debian and Ubuntu, copy its certificate into `/usr/local/share/ca-certificates`, under a name that ends in `.crt`, and give `update-ca-certificates`. What changes there later, a service reads when it starts again.

### The LTI tool

Learners who come from a learning platform need the [LTI tool](lti-tool.md). Have the name `lti` of the domain lead to the machine too, or be in a certificate of your own, and add the tool, on the first day or while candidates answer:

```sh
installation/installation.sh add-lti-tool
```

It makes the tool's password, key, and database, and starts it. Copy `/etc/provatia` again, since two secrets are new in it.

### The first organisation

```sh
installation/installation.sh new-customer
```

The command asks for the name of the organisation, and for the name and the email address of its first administrator, who creates the others. It prints an invitation link, which the operator hands to the administrator: through it they set a password and enrol in two-step verification, once, within 72 hours, and go on with the [staff guide](staff-guide.md). An email address belongs to one staff member of the installation.

An organisation is bound to a tenant of the kernel, through an API credential of that tenant. On [several machines](#on-several-machines) these commands of the two services create it:

```sh
tenant=$(provatia-kernel tenant create --name "Example School")
credential=$(provatia-kernel credential issue --tenant "$tenant" \
  --scope content:read --scope content:write --scope deliveries:read --scope deliveries:write \
  --scope attempts:read --scope attempts:write --scope events:read --scope results:read --scope results:score)
organization=$(provatia-platform organization create --name "Example School" <<<"$credential")
provatia-platform staff create-administrator --organization "$organization" \
  --email-address rina@example.org --display-name "Rina Halim"
```

Give this credential to no other client: the kernel starts an attempt for whoever holds one with `attempts:write`, with no access code, window, or invigilator's admission, and the organisation's audit trail does not show it. It therefore refuses the tenant a second one.

Learners of a learning platform come through a [registration](lti-tool.md#learning-platforms) of it, which is given [a tenant of its own](lti-tool.md#an-organisation-that-has-the-assessment-platform-too).

## In front of the services

A service holds up to 66 kB for each waiting request ([Capacity](kernel.md#capacity)) and does not count them by address, so one address could take what an instance keeps for everyone. The proxy that publishes the services counts them:

| Bound, for each client address | Value | Because |
|---|---|---|
| Requests in progress at one service, on whichever connection, beyond which one is answered 429 | 2,000 | The room of 1,000 candidates that `specs/platform/performance` "Admitting an examination room" admits may share its school's address, and each holds one waiting request and makes one more at a time. One address then takes a fifth of the 10,000 waiting candidates an instance is sized for. Raise it for an address known to carry a larger room |
| Lookups of score reports, `GET /v1/reports/`, beyond which one is answered 429 | 1 a second, in bursts of 10 | A person types a number or opens one QR code at a time; a script that tries numbers then needs 2<sup>79</sup> seconds on average to find one of 80 bits ([Score reports](threat-model.md#score-reports)). Chosen, not measured |
| Requests to the assessment platform by which a password is given or set, those of a sign-in, a confirmation of who one is, a change of a password, and a link, beyond which one is answered 429 | 2 a second, 60 at once | Each has a hash computed, one at a time for each CPU, so an address that sends them without end keeps the staff of every organisation from signing in. The staff of a school may share its address as the day begins. Chosen, not measured |

To change one, edit `/etc/provatia/containers/proxy/nginx.conf`, and have the proxy read it with `installation/installation.sh compose exec proxy nginx -s reload`. An upgrade puts the file of its release there, so make the change again after it.

| Not counted | Because |
|---|---|
| Files: `/candidate/`, `/staff/`, `/player/`, and `/v1/assets/` | A page loads about ten at a time, and the proxy, which buffers them, holds them for a slow browser in place of the service |
| Requests of the LTI tool and the assessment platform to the kernel | Each holds a waiting read of the kernel's event log for each learning platform or organisation |

- The proxy takes a body in whole before it passes it on, nginx in files on its volume, so that a candidate's file that arrives for half an hour holds nothing of the kernel meanwhile. Behind a proxy that passes it on as it comes, [51 candidates](kernel.md#limits) who send large files slowly keep the others' waiting.
- It also takes an answer in as fast as a service writes it, nginx in files of up to 1 GB, and holds it for a client that reads slowly. One that does not would let a few slow clients keep every turn of the [exports of results](platform.md#limits), each of which lasts until its last byte is taken.
- The proxy waits 13 minutes for an answer, and 3 for a service to take more of a body, since the kernel has [10 minutes](platform.md#limits) for an author's package or file. A proxy that gives up sooner, nginx after 60 seconds unless told otherwise, answers 504 while the import goes on.
- A bound on connections would not do: over HTTP/2 one connection carries many requests. The player sends a save again after a 429 ([The life of an answer](player.md#the-life-of-an-answer)).
- Over plain HTTP the proxy passes on the proof for a [certificate](#the-certificate), sends on to HTTPS only the pages of the assessment platform, whose address people type, and answers 403 to every API: a client given an `http` address by mistake would otherwise send its secret in the clear with each request, and nobody would learn of it.
- The services speak plain HTTP to the proxy, so between machines their network encrypts ([Between the services](data-protection.md#between-the-services)).
- A service closes a connection on which no request has come for 30 seconds, and the proxy closes its own after 20. A proxy that keeps them longer now and then sends a request as the service closes the connection, and answers it 502.
- While a service does not answer, the proxy shows `installation/proxy/away.html` in its place, in both languages.

Docker must show the proxy the address of each client, which rootless Docker does not by default: every client then counts as one.

## Configuration

Every setting is an environment variable. A command reads those it uses, and stops before it does anything, with exit status 2 and the variable's name, when one is missing or invalid. `installation/compose.yaml` sets those that an installation on one machine needs. What it leaves out goes into a Compose file of your own, under the `environment` of the service, which a line at the end of `/etc/provatia/installation.env` adds:

```sh
COMPOSE_FILE=$COMPOSE_FILE:/etc/provatia/compose.yaml
```

`installation/installation.sh compose up --detach` then starts again each service whose settings changed.

### Of every service

`<PREFIX>` is `PROVATIA_` for the kernel, `PROVATIA_LTI_` for the LTI tool, and `PROVATIA_PLATFORM_` for the assessment platform:

| Variable | Read by | Value |
|---|---|---|
| `<PREFIX>DATABASE_URL` | Every command but `openapi`; required | The `postgres://` URL of the service's own [database](#databases) |
| `<PREFIX>LISTEN_ADDRESS` | `serve` | The address and port; `0.0.0.0:8080` for the kernel when unset, `0.0.0.0:8081` for the LTI tool, and `0.0.0.0:8082` for the assessment platform |
| `<PREFIX>OTLP_ENDPOINT` | `serve` | The `http://` base URL of an OpenTelemetry collector's OTLP/HTTP receiver; when unset, nothing is exported ([Logs and telemetry](operating.md#logs-and-telemetry)) |

Two dependencies read the environment too:

| Dependency | Reads |
|---|---|
| `sqlx`, connecting to a database | What the URL leaves out, from libpq's variables, such as `PGPASSWORD` and `PGSSLROOTCERT`, and from the password file ([`PgConnectOptions`](https://docs.rs/sqlx/latest/sqlx/postgres/struct.PgConnectOptions.html)) |
| `reqwest`, exporting telemetry, and calling the kernel, a learning platform, or the service of a bucket | `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, and `NO_PROXY` ([Proxies](https://docs.rs/reqwest/latest/reqwest/#proxies)) |

### Of the kernel

`serve` reads these besides, `tenant delete` those of the object store, the first four, and `replace-key` and `replace-lost-key` the two keys:

| Variable | Required | Value |
|---|---|---|
| `PROVATIA_OBJECT_STORE_URL` | Yes | `file://` and the absolute path of an existing directory, or `s3://` and the name of an existing bucket ([Object store](#object-store)) |
| `PROVATIA_S3_ENDPOINT` | With a bucket | The base URL of the S3-compatible service, which the kernel addresses with the bucket in the path |
| `PROVATIA_S3_ACCESS_KEY_ID`, `PROVATIA_S3_SECRET_ACCESS_KEY` | With a bucket | The static credential requests to the service are signed with; a credential of a machine or a role is not read |
| `PROVATIA_S3_REGION` | No | The region the requests are signed for; `us-east-1` when unset |
| `PROVATIA_DATABASE_POOL_SIZE` | No | The most connections an instance keeps to the database for requests; `32` when unset |
| `PROVATIA_CAT_CREDENTIAL_KEY` | To deliver adaptive sections, and for `replace-key` and `replace-lost-key` | The [key](#keys) that seals the credentials of [CAT engines](kernel.md#cat-engines) |
| `PROVATIA_SECOND_CAT_CREDENTIAL_KEY` | For `replace-key` | A second key, while [one replaces the other](operating.md#replacing-a-key) |
| `PROVATIA_ALLOW_INSECURE_CAT_ENGINES` | No | `true` lets the kernel call CAT engines over `http` and at internal addresses; `false` when unset |

### Of the assessment platform

| Variable | Read by | Value |
|---|---|---|
| `PROVATIA_PLATFORM_KERNEL_URL` | `serve`, `organization create`, `organization replace-credential` | The [kernel's base URL](#urls), such as `https://kernel.example` |
| `PROVATIA_PLATFORM_PUBLIC_URL` | `serve`, `staff create-administrator`, `staff reset` | The base URL at which browsers reach the platform, such as `https://platform.example/`, without a path, since the interfaces are served at the root of their origin. A [sign-in link](platform-api/conventions.md#secrets) is a page under it, and a [changing request with a staff session](platform-api/conventions.md#requests-from-another-origin) is accepted from its origin alone |
| `PROVATIA_PLATFORM_SECRET_KEY` | `serve`, `replace-key`, `replace-lost-key`, and the commands of `organization` that store or read a secret: `create`, `replace-credential`, `rotate-report-key`, `revoke-report-key` | The [key](#keys) that seals the secrets the platform reads back |
| `PROVATIA_PLATFORM_SECOND_SECRET_KEY` | As the key before; `replace-key` needs it | A second key, while [one replaces the other](operating.md#replacing-a-key) |
| `PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY`, `PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY` | `serve` | The absolute paths of the bundles that `pnpm build` writes to `packages/staff-interface/dist` and `packages/candidate-interface/dist` |
| `PROVATIA_PLATFORM_FONT_DIRECTORY` | `serve` | The absolute path of the fonts the [documents of score reports](staff-guide.md#print-the-score-reports) are drawn in: the directory `fetched/` beside `crates/provatia-platform/fonts/fetch-fonts.sh`, which fetches them. `serve` refuses a directory that lacks one |

The commands need every one of these but the second key. The release image holds both bundles and the fonts, and sets the last three.

### Of the LTI tool

| Variable | Read by | Value |
|---|---|---|
| `PROVATIA_LTI_KERNEL_URL` | `serve`, `platform`, `link bind` | The [kernel's base URL](#urls), such as `https://kernel.example/` |
| `PROVATIA_LTI_PUBLIC_URL` | `serve` | The base URL at which learning platforms and browsers reach the tool, such as `https://lti.example/`. A proxy that publishes it under a path removes the path |
| `PROVATIA_LTI_SECRET_KEY` | Every command but `migrate` | The [key](#keys) that seals the API credentials and the signing keys |
| `PROVATIA_LTI_SECOND_SECRET_KEY` | As the key before; `replace-key` needs it | A second key, while [one replaces the other](operating.md#replacing-a-key) |
| `PROVATIA_LTI_PLAYER_DIRECTORY` | `serve` | The absolute path of the player bundle, which `pnpm build` writes to `packages/player/dist/bundle`. The release image sets it |

The commands need every one of these but the second key.

### URLs

The kernel's base URL is one for the service that calls it and for the browsers of candidates, who get it from that service. It has no path, query, or fragment, since the player asks for the kernel's paths at the root of its origin, and no user name or password, since the services log the addresses they call.

### Keys

A key is 32 random bytes in base64, as `openssl rand -base64 32` prints them. It seals with AES-256-GCM what a service must read back, so that a copy of the database alone tells no secret. A service records the first key that its database is given, and refuses to start under another. The kernel, which needs one for adaptive sections alone, also refuses to start without it while a section it created on a CAT engine has not ended.

## Databases

Each service has a database of its own, of PostgreSQL 17 or later, and of the encoding `UTF8`, whatever its locale:

- A server gives its databases the encoding of the locale it was set up with. Where that is another, the encoding is named: `CREATE DATABASE provatia OWNER provatia TEMPLATE template0 ENCODING 'UTF8'`. `migrate` refuses any other, since a database keeps the one it was created with.
- The user of its URL owns it, and has `CREATEROLE`, since the migrations create the roles that keep one customer's rows from another's requests.
- `temp_file_limit`, which only a superuser changes, allows its connections 700 kB or more, as it does unless it was set. The kernel and the assessment platform write a file of that size there before each [note](kernel.md#outages) that they serve, and do not start on a database that refuses it.
- One server for all three lets a [backup](operating.md#backup), and a [standby](#on-several-machines), hold them as of one moment, which an entry that names an attempt needs.
- A database on another machine is given with `?sslmode=verify-full`, or with `?sslmode=disable` for plain text inside a private network. A service refuses to start on a URL that states neither, since the connection would go on unencrypted when the server offers no TLS, or trust any certificate. Where a provider's certificate is of an authority of its own, `&sslrootcert=` after the first gives the path of its file in the container; where it does not name the host, as Cloud SQL's does not by default, choose an authority there whose certificates do, or run the provider's proxy beside the service and give its address with the second.

An instance holds at most this many connections, which `max_connections` of the server must cover, with those of one more kernel during an upgrade:

| Instance of | To its database |
|---|---|
| The kernel | 38: `PROVATIA_DATABASE_POOL_SIZE` for requests, `32` when unset, 2 for notifications, and 4 for the [work](kernel.md#background-work) that one instance does for all, which requests so never hold up |
| The assessment platform | 12: 10 for requests and what no request triggers, and 2 for notifications |
| The LTI tool | 10 |

The server counts more while commits wait for a [standby that is lost](operating.md#when-answers-wait-for-a-standby).

### Write-ahead log flush

A commit waits until PostgreSQL's write-ahead log is on the disk (PostgreSQL 17 documentation, "Write Ahead Log", `synchronous_commit`), and the reference environment, whose times [`performance/baseline.md`](../performance/baseline.md) records, keeps that log in memory. On an installation, a start, a save, a move, a submission, or a completion therefore takes longer than there by one flush. `pg_test_fsync` measures it on the file system that holds the log:

```sh
pg_test_fsync --filename="$PGDATA/pg_wal/pg_test_fsync.out"
rm "$PGDATA/pg_wal/pg_test_fsync.out"
```

The time it reports for one 8 kB write with the method that `SHOW wal_sync_method` names is that flush. The 99th percentiles recorded for a save and a completion leave most of their budgets for it.

## Object store

| Backend | Needs |
|---|---|
| A filesystem directory | The same directory mounted by every instance of the kernel, as a volume the hosts share. An instance does not [start](operating.md#health) where it is not mounted |
| A bucket of an S3-compatible service | The variables `PROVATIA_S3_*`, whose credential may list the bucket and read, write, and delete its objects, and a lifecycle rule that aborts a multipart upload not completed within 1 day (`AbortIncompleteMultipartUpload`, `DaysAfterInitiation` 1); without it, the bucket keeps the parts of every upload whose instance stopped |

The API behaves the same on both, and the kernel's tests run on each ([Testing](testing.md)). Their S3-compatible service is SeaweedFS; no other was tried. To move the objects from one to another, stop the kernel, and copy every object at its key, that at `installations/<identifier>` too, by which an instance knows the store.

## Clocks

PostgreSQL's clock gives the kernel and the assessment platform their time, and the LTI tool that of an expiry, so instances on computers whose clocks differ agree on when an examination opens and an attempt ends, and delete nothing that is still valid. The clock of an instance's own computer still decides:

| Service | What | Off by more than | Then |
|---|---|---|---|
| Kernel | Whether an asset URL is [valid](kernel-api/assets.md#validity-and-caching) | 1 hour | A URL just given is refused with `grant_expired` |
| | Whether an object that no row names is old enough to remove | About 30 minutes from the object store's | An object just stored is removed before a row names it |
| Assessment platform | What a staff member's screen calls open, over, or of today | Some minutes | A room is said to be over before its hour, or open after it |
| | The time that a candidate's page goes by, the `Date` of the answers, which a proxy before the platform may write | 1 minute | The page tells wrongly how long it is until a turn, or whether another attempt may still be started. PostgreSQL's clock decides who may start |
| LTI tool | The times in the messages it signs and checks | 60 seconds | Launches are refused, and a learning platform may refuse the tool's scores |

So keep the computers of the instances on one time, as NTP does, and the computer of PostgreSQL with them, since a staff member's authenticator counts the periods of its codes by the time of day.

When PostgreSQL's clock is wrong:

| It | Then |
|---|---|
| Is behind | Examinations open and end later by as much, and whoever enters before is refused. What an instance that was lost had claimed before the clock went back, such as a rescoring, waits until the clock is right |
| Is set forward by more than 10 seconds while the services serve, be it to set it right | They take the step for an [outage](kernel.md#outages), and log it as one: whoever is writing keeps the time they had, and the close and the end of what is open, if less than 24 hours away, come later by up to the step |

Set it right between examinations, where that can wait. Where it cannot, have staff set back afterwards **Nobody starts after** and **Everyone stops at** of each examination that was open, first those of its rooms that have times of their own, and then in its **Settings**. A client of the kernel does so with the `ends_at` of its deliveries.

A list that joins what two servers of PostgreSQL recorded, the kernel's and the assessment platform's, may show it in another order where their clocks differ: [everything that happened](staff-guide.md#help-one-candidate) to a candidate, and the [report](staff-guide.md#closing-and-the-report) of an examination. After a read that returned events, `provatia.platform.event_log.lag` counts from the time the kernel gave the first of them, by the clock of the assessment platform's computer, and is off by the difference until the next read ends, up to 55 seconds later: a clock 65 seconds ahead can raise its [alarm](operating.md#what-to-watch).

## On several machines

An installation that goes on when a machine is lost has everything twice, and its databases three times:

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
| A host of instances | The other serves | Two instances of each service, with the same variables and keys, and a proxy that sends requests only where [readiness](operating.md#health) answers 200 |
| A proxy | Nothing is reached until its address has moved to the other | A tool that moves an address, such as keepalived |
| A standby | Nothing changes | A second standby |
| The primary | Nobody saves until an operator has [promoted a standby](operating.md#promoting-a-standby). Answers wait on the candidates' devices | [The servers](#setting-up-the-servers) below |
| A machine of the object store | What the store's own guide says | A directory that both hosts mount from storage that outlives a machine, or a bucket of a store that does |

By its own guide ("Failover Master Server", "Replication", "Filer Store Replication"), SeaweedFS needs for this three masters, `-defaultReplication=001` over three machines, and one metadata store that its filers share. That was not tried here.

A provider's bucket, managed database with a standby, and balancer take the place of the object store, the servers of PostgreSQL, and the address that moves between the proxies:

- Ask of the database whether a commit waits for the standby.
- Take a balancer that passes on connections, with the address of each client, by which the proxies [count](#in-front-of-the-services). A balancer of requests in place of the proxies fails some of them: AWS's Application Load Balancer keeps an idle connection for 60 seconds unless told otherwise ("Connection idle timeout" in its guide), and told less than 55 it cuts off the requests that wait so long for an event.

### Images of your own registry

`Dockerfile` builds the image of each service, so that hosts without a checkout get them from a registry:

```sh
docker build --target kernel --tag provatia-kernel .
docker build --target lti-tool --tag provatia-lti-tool .
docker build --target platform --tag provatia-platform .
```

Each holds one statically linked executable, and in `/etc/ssl/certs/ca-certificates.crt` the public certificate authorities, with which it checks the servers it connects to. Where one of these has a certificate of your institution's own authority, mount a list that holds it too over that file. An image runs as the user and group 10001, and reads its configuration from its environment. It runs `serve` by default, and any other command given to it. The kernel's holds the directory `/var/lib/provatia` for a filesystem object store. In `/usr/share/doc/provatia-<service>/` each holds the licences and notices of what it is built from, and `provatia-<service>.cdx.json`, its software bill of materials, for a scanner that looks for known flaws. Give `docker run` the option `--stop-timeout 30` ([Stopping](operating.md#stopping)).

### How much is lost with the primary

The operator chooses, and [tells the customers](data-protection.md#what-an-operator-tells-its-customers):

| | Each answer waits for one of two standbys | Nothing waits for the standby |
|---|---|---|
| For | An examination that decides something | Exercises, and tests that can be taken again |
| Servers | 3 | 2 |
| `synchronous_standby_names` | `'ANY 1 (a, b, c)'` | Empty |
| Lost with the primary | No answer that a candidate saw as saved | The answers that the standby lacked: those of the last moment, or of all the time it was away |
| A candidate is told | Nothing | "Reload the page, then look through your answers. One that you gave just before the interruption may be missing". Until they reload, the page shows such an answer as saved |
| Both, or the one, standby lost | Nobody saves until an operator [stops the waiting](operating.md#when-answers-wait-for-a-standby) | Nothing changes |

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

- `max_connections` covers the 120 connections of two instances of each service, and the 38 of a third kernel during an [upgrade](operating.md#upgrades).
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

The services name the address in the URLs of their databases, as in `postgres://provatia:<password>@<address>:5432/provatia`, with the `sslmode` of [Databases](#databases).
