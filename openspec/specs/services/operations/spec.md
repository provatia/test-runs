# services/operations Specification

## Purpose

Defines what the kernel, the LTI tool, and the assessment platform do alike as services: how each is distributed, configured, migrated, watched, and stopped, what it asks of others, what a browser may do with its answers, and what its log and telemetry hold. What one of them does besides stands in its own specifications.

## Requirements

### Requirement: Release image
Each service SHALL be distributed as a container image that runs its executable, serves the player's or the interfaces' files from the image, and takes its configuration only from the environment variables of "Configuration from the environment".

#### Scenario: Kernel run from its image
- **WHEN** an operator on a machine with only a container runtime starts PostgreSQL, runs the image's migration command against it, and then runs the image with the database URL and a filesystem object store directory
- **THEN** the readiness endpoint reports ready, and a request with an API credential issued from the image's command line lists the tenant's content

#### Scenario: LTI tool run from its image
- **WHEN** an operator runs the image's migration command against a PostgreSQL database, registers the test learning platform and binds a link with the image's commands, and runs the image with the kernel's URL
- **THEN** a learner's launch from the test learning platform shows the player

#### Scenario: Assessment platform run from its image
- **WHEN** an operator runs the image's migration command against an empty database, creates an organisation and an administrator with the image's commands, and runs the image
- **THEN** the administrator opens the invitation link at the image's address and signs in to the staff interface

### Requirement: Installation that runs unattended
The Compose files of the release SHALL have each of their services started again when it stops by itself and when its host has started again, and SHALL bound what is kept of its log, so that no log fills the disk that the databases write to.

#### Scenario: Installation left to itself
- **WHEN** an operator starts the services by the Compose files and their proxy
- **THEN** Docker starts each container again that stops by itself, and deletes the oldest of its log beyond the bound

### Requirement: Configuration from the environment
Each service SHALL read its configuration from environment variables whose names begin with a prefix, `PROVATIA_` for the kernel, `PROVATIA_LTI_` for the LTI tool, and `PROVATIA_PLATFORM_` for the assessment platform, each command only those it uses, and SHALL stop before doing anything, with exit status 2 and a message naming the variable and not its value, when a variable the command needs is missing or holds an invalid value.

#### Scenario: Required variable missing
- **WHEN** an operator runs `provatia-kernel serve` or `provatia-kernel migrate` without `PROVATIA_DATABASE_URL`, `provatia-lti-tool serve` without `PROVATIA_LTI_PUBLIC_URL`, or `provatia-platform serve` without `PROVATIA_PLATFORM_KERNEL_URL`
- **THEN** the command exits with status 2, naming the variable, and the service's database is unchanged

#### Scenario: Invalid value
- **WHEN** the kernel is started with `PROVATIA_DATABASE_POOL_SIZE` set to `many`
- **THEN** it exits with status 2 and a message naming `PROVATIA_DATABASE_POOL_SIZE`

#### Scenario: Command given the database URLs alone
- **WHEN** `provatia-kernel migrate`, a `provatia-kernel tenant` command, or a `provatia-kernel credential` command runs with the database URL variables set and no object store configured
- **THEN** it reads the database URLs alone and runs

#### Scenario: Address of the kernel with a path
- **WHEN** an operator runs `serve` of the LTI tool or of the assessment platform with an address of the kernel that has a path, such as `https://platform.example/kernel/`, though a candidate's browser asks for the kernel's paths at the root of its origin
- **THEN** the command exits with status 2, naming the variable

### Requirement: Exit status of a command
A command of a service SHALL exit with status 0 when it did what it was given, with status 2 when it refused and changed nothing, since what it was given or what it found must change before it can succeed, and with status 1 when it failed otherwise, such as at a database or a kernel that does not answer. A refusal or a failure SHALL be written to standard error.

#### Scenario: Refusal and failure of a command
- **WHEN** an operator gives a command what it refuses, as an unknown tenant to `provatia-kernel credential list`, or a revoked API credential to `provatia-lti-tool platform register` or `provatia-platform organization create`, and then what it takes, while the database or the kernel it needs does not answer
- **THEN** the first exits with status 2 and the second with status 1, and nothing is registered or created

### Requirement: Version of a release
The executable of each service SHALL print its name and the version of its release when it is run with `--version`, and SHALL name that version in the log record it writes once it listens, so that an operator can tell which release an instance runs.

#### Scenario: Version of a running instance
- **WHEN** an operator runs `provatia-kernel --version`, and starts `provatia-kernel serve`
- **THEN** the command prints the version and exits with status 0, and the instance's record `listening` names the same version

### Requirement: Database over a network
A service SHALL refuse to start, with exit status 2 and naming the variable, when the URL of a database names a host other than the machine it runs on and states no `sslmode`, so that no connection goes on unencrypted, or trusts any certificate, without the operator having written so.

#### Scenario: Database on another machine
- **WHEN** an operator starts `serve` of a service with a database URL whose host is `db.example` and that states no `sslmode`
- **THEN** it exits with status 2, naming the variable and `sslmode` and not the password, and starts once the URL states `sslmode=verify-full` or `sslmode=disable`

### Requirement: Migrations by a command
Each service SHALL apply the migrations of its schema through its command `migrate` alone, to every database it is configured with, and applying them again SHALL change nothing. Every other command SHALL refuse a database that lacks a migration of its release, or holds one as it stood before an edit, with exit status 2.

#### Scenario: Migrations applied twice
- **WHEN** an operator runs `provatia-lti-tool migrate` twice on an empty database
- **THEN** both runs exit with status 0, and the database holds each table of the tool's schema, with each migration recorded once

#### Scenario: Migration forgotten
- **WHEN** an operator runs any command of the LTI tool but `migrate`, or `provatia-platform serve`, on an empty database, or on one that lacks the last migration of the release
- **THEN** the command exits with status 2, naming the command that migrates, and changes nothing

### Requirement: Backup of an installation
The guide SHALL give the commands that back up the three databases of an installation as of one moment, and its object store after them, while the services serve, and that restore both into an empty installation, so that no service names what another does not hold.

#### Scenario: Installation backed up during an examination
- **WHEN** the commands of the guide back up an installation while candidates start an examination of the assessment platform, everything the installation held is deleted, and its commands restore the backup
- **THEN** every candidate goes on with the attempt they had started, or starts one where the backup does not hold it, and ends it

### Requirement: Health reporting
Each service SHALL serve two endpoints that take no credential: `/health/live`, which answers 200 while the process runs, and `/health/ready`, which answers 200 when each database of the service, and what else its own specification names, answers the instance within 10 seconds, as long as a request waits for a connection, and 503 otherwise and from a termination signal on. An instance SHALL log each dependency that did not answer, and why.

#### Scenario: Database unreachable
- **WHEN** one of the databases of an instance becomes unreachable
- **THEN** `/health/ready` answers 503 and `/health/live` still answers 200

### Requirement: Stopping
From a termination signal on, an instance SHALL accept requests for 5 seconds more, since Kubernetes stops routing to a pod while it signals it (its documentation, "Termination of Pods"), each answer closing its connection. It SHALL then accept no connection, answer a request arriving within 1 second on an open one, answer each request that waits for a change as if its wait had elapsed, complete those in progress within 20 seconds, and exit with status 0 within the 30 seconds Kubernetes grants.

#### Scenario: Termination while routed
- **WHEN** a request reaches an instance after a termination signal and before the 5 seconds have passed
- **THEN** the request is answered while readiness answers 503, and the instance accepts no connection once the 5 seconds have passed

#### Scenario: Request as the instance stops accepting
- **WHEN** a request is sent as the 5 seconds end, on a connection the instance has answered before the signal, or on one that has carried none yet
- **THEN** the request is answered, and the answer closes the connection (`Connection: close`, RFC 9112, section 9.6)

#### Scenario: Termination while idle
- **WHEN** a termination signal reaches an instance serving no request
- **THEN** the instance exits with status 0 within 25 seconds of the signal

#### Scenario: Termination during a save
- **WHEN** a termination signal arrives while the kernel records a candidate's response
- **THEN** the response is recorded and acknowledged before the process exits

#### Scenario: Termination during a wait
- **WHEN** a termination signal reaches an instance of the kernel on which a candidate's request has 40 seconds of its wait left, or one of the assessment platform on which those of 200 waiting candidates are open
- **THEN** each request is answered with the state as it is once the instance accepts no connection, and the instance exits within 25 seconds of the signal

### Requirement: Slow request heads
A service SHALL close a connection that has not sent the whole head of a request within 30 seconds of starting to read it, the wait of an idle connection for its next request included, so that clients sending their heads slowly hold no connections for long.

#### Scenario: Request head sent slowly
- **WHEN** a client opens a connection, sends part of a request's head, and sends nothing more
- **THEN** the service closes the connection 30 seconds after it started reading the head, and answers no request on it

### Requirement: HTTPS alone
Every answer of a service SHALL carry `Strict-Transport-Security: max-age=31536000; includeSubDomains`, so that a browser that has reached it once over HTTPS sends it no request over HTTP for a year, on which a person on the network would read a password typed into the sign-in page (OWASP ASVS 5.0.0, requirement 3.4.1).

#### Scenario: Pages and answers read over HTTPS
- **WHEN** a browser opens the sign-in page of the staff interface, the address of an answer of the assessment platform's API, and the LTI tool's key set
- **THEN** each response carries `Strict-Transport-Security: max-age=31536000; includeSubDomains`

### Requirement: Addresses kept from other sites
Every answer of a service SHALL carry `Referrer-Policy: same-origin`, and a page of the LTI tool `strict-origin`, so that a browser names to no other site an address, which may hold a grant, a login hint, or the number of a score report (OWASP ASVS 5.0.0, requirement 3.4.5). The tool's pages name its origin, since under `same-origin` a browser posts a deep linking response with `Origin: null`, which a learning platform may refuse.

#### Scenario: Page and answer of the LTI tool
- **WHEN** a login request arrives from an issuer that is not registered, and a browser opens the key set
- **THEN** the page that refuses the login carries `Referrer-Policy: strict-origin`, and the key set `Referrer-Policy: same-origin`

#### Scenario: Page of a score report
- **WHEN** a browser opens the page of a score report, or the address of an answer of the assessment platform's API
- **THEN** the response carries `Referrer-Policy: same-origin`

#### Scenario: Asset that loads from another site
- **WHEN** a browser opens the address of an asset at the kernel
- **THEN** the response carries `Referrer-Policy: same-origin`

### Requirement: Answers a browser does not run
An answer of a service that is neither a page nor a file SHALL carry `Content-Security-Policy: default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox`, and every answer `X-Content-Type-Options: nosniff`, so that a browser that opens its address runs nothing of it, shows it in no frame, and reads it as no other type than the one stated (OWASP ASVS 5.0.0, requirements 3.4.3, 3.4.4, and 3.4.6).

#### Scenario: Answer opened in a browser
- **WHEN** a browser opens the address of an item at the kernel without an API credential, that of an answer of the assessment platform's API, or the LTI tool's key set
- **THEN** the answer carries both headers, and `Cache-Control: no-store`

### Requirement: Answers a browser does not keep
An answer of a service SHALL carry `Cache-Control: no-store`, so that a computer that candidates or staff share keeps no question, response, or result in its browser's cache, unless it is a page, a file of a bundle, or an asset at its asset URL, which is stored until the URL expires ("Asset URL lifetime" in `specs/kernel/candidate-session`).

#### Scenario: Attempt read in a browser
- **WHEN** a candidate's browser reads the item on screen, saves a response, downloads a file of the attempt, ends the attempt, and reads its review
- **THEN** each response carries `Cache-Control: no-store`

#### Scenario: Computer shared after an attempt
- **WHEN** a candidate ends an attempt in a browser, goes back to its page, and closes the browser
- **THEN** the player shows the completed attempt, and the browser's cache on disk holds no response of the HTTP API but assets

### Requirement: Files of a bundle
A service SHALL send a script or a stylesheet of the player or of an interface as a copy compressed when the bundle was built, with Brotli or else gzip, to a browser that accepts the coding. It SHALL let a browser keep a file whose name is derived from its content for a year without asking for it again, SHALL have a browser ask whether any other file changed before each use, and SHALL answer 404 for a file of that kind it does not hold.

#### Scenario: First load of a bundle
- **WHEN** a browser that accepts Brotli and gzip loads the staff interface for the first time, and one that accepts gzip alone the player
- **THEN** each script and stylesheet arrives compressed, with Brotli for the first and with gzip for the second

#### Scenario: Bundle loaded again
- **WHEN** the browser loads the staff interface, or the player's page, again on the next day, after no new release
- **THEN** it asks whether the page, or `provatia-player.js`, changed, and asks for no script whose name is derived from its content

#### Scenario: File of an earlier release
- **WHEN** a page open since an earlier release asks for a script that the release installed since does not hold
- **THEN** the service answers 404, with no page in the script's place and no instruction to keep the answer

### Requirement: Bounded requests to another service
Every request that the LTI tool and the assessment platform make, to the kernel or to a learning platform, SHALL fail when no connection is made within 10 seconds, or when its response is not read within 30 seconds of sending, beyond the wait a waiting read of the event log asks for.

#### Scenario: Key set URL that never answers
- **WHEN** a launch needs a key set whose URL accepts the connection and never answers
- **THEN** the LTI tool refuses the launch 30 seconds after sending the request for the key set

#### Scenario: Score service that accepts no connection
- **WHEN** the learning platform's score service accepts no connection
- **THEN** the request to the score service fails 10 seconds after the LTI tool began to connect, and the score stays waiting

#### Scenario: Kernel that never answers
- **WHEN** an author imports a package while the kernel accepts the connection and never answers
- **THEN** the assessment platform responds with 503 and `kernel_unavailable` 30 seconds after sending its request

### Requirement: Redirects not followed
The LTI tool and the assessment platform SHALL follow no redirect that the kernel or a learning platform answers a request with, and SHALL treat it as a failure, since the address an operator gave is the one trusted with a credential, a score, or candidates' data, and a browser's rule turns a redirected `POST` into a `GET`, whose answer says nothing of the request.

#### Scenario: Score service that redirects
- **WHEN** the learning platform's score service answers a score with 303 and the address of its sign-in page, which answers 200
- **THEN** the score stays waiting and is retried on the schedule, and the LTI tool logs an error naming the learning platform

#### Scenario: Kernel that redirects
- **WHEN** the kernel's address answers a request with 307 and another address
- **THEN** nothing is sent to the other address, and the request fails

### Requirement: Requests through a database failure
A request whose database server is gone SHALL be answered with 503 within 1 minute of the server's last answer, by an API with the code `temporarily_unavailable` and by the LTI tool with a page that tells the user to try again in a moment, and the instance SHALL serve requests again within 1 minute once another server answers in its place. A request that waits for a change SHALL hold no connection meanwhile, and SHALL NOT be ended so for its wait.

#### Scenario: Database server gone during requests
- **WHEN** the server is gone while every connection of an instance serves a request, and the database answers on new connections
- **THEN** each request is answered with 503, and the instance then serves the next

#### Scenario: Database server stopped during requests
- **WHEN** the server ends the connection of a request it serves, as it does when it stops, and answers on new connections
- **THEN** the request is answered with 503, and the instance then serves the next

#### Scenario: Database server gone between requests
- **WHEN** the server is gone while no connection of an instance serves a request, and the database answers on new connections
- **THEN** the next request is served

#### Scenario: Request while the database server is gone
- **WHEN** the host of the database server is gone as a user follows a login initiation
- **THEN** the LTI tool answers with 503 and a page that says to try again in a moment

#### Scenario: Database server gone as a wait ends
- **WHEN** the server is gone as a candidate's request to the kernel that waited for a change reads the attempt's state again
- **THEN** the request is answered with 503 and `temporarily_unavailable`, which a page of any origin can read

#### Scenario: Wait longer than a silence
- **WHEN** a request to the kernel for an attempt's state and one for events wait for 55 seconds, and nothing changes
- **THEN** each is answered with 200 once its wait has elapsed

### Requirement: Structured logs
Each service SHALL write its log to standard output as structured records, one for each request, holding the method, the route it matched, the status, the duration, and the `code` of a refusal. A request dropped before its response, as when its client closes the connection, SHALL be recorded with the error `aborted` in place of the status, in its log record and in its metrics.

#### Scenario: Request record
- **WHEN** the kernel answers a request for `/v1/content/itm_01`
- **THEN** one structured record on standard output holds the method, the route `/v1/content/{content}`, the status, and the duration

#### Scenario: Request whose client disconnects
- **WHEN** a client closes its connection while its waiting read of the event log is open
- **THEN** one structured record holds the route `/v1/events`, the error `aborted`, and no status, and the request metrics count the request with the error type `aborted`

### Requirement: Who made a request
The record of a request SHALL name, once the request is authenticated, who it came from: at the kernel the tenant, and the API credential or the attempt; at the assessment platform the staff member, the platform credential, or the entry.

#### Scenario: Record of a refusal
- **WHEN** an API credential without the scope `deliveries:write` asks the kernel for a delivery, and a candidate asks for another candidate's attempt
- **THEN** the record of the first holds the code `missing_scope` and the credential's identifier, and that of the second the code `not_found` and the identifier of the candidate's own attempt

#### Scenario: Refusal of staff
- **WHEN** a marker asks the assessment platform for the staff members, and a platform credential without the scope `candidates:read` for the candidates
- **THEN** the records of the two requests hold the refusals' codes, and the identifiers of the marker and of the credential

### Requirement: Metrics and traces
Each service SHALL export through OpenTelemetry, to the endpoint its configuration sets, a trace and the duration of each request, the share of its connections to each database in use, and the metrics its own specification names, and SHALL attempt no export when no endpoint is set.

#### Scenario: Collector configured
- **WHEN** an OpenTelemetry endpoint is configured and a candidate saves a response
- **THEN** the collector receives a trace of the request, and the request counters and latency histogram include it

#### Scenario: No endpoint configured
- **WHEN** the kernel runs with no OpenTelemetry endpoint configured, a collector listens on `127.0.0.1:4318`, the default OTLP/HTTP address, and a candidate saves a response
- **THEN** the collector receives nothing

#### Scenario: Only the standard endpoint variable set
- **WHEN** the kernel runs with `OTEL_EXPORTER_OTLP_ENDPOINT` naming a collector and no endpoint of its own configured, and a client lists content
- **THEN** the collector receives nothing

#### Scenario: Database connections in use
- **WHEN** 8 connections of a database's pool of 32 are in use
- **THEN** the metric of connections in use reports 0.25 for that database

### Requirement: Trace context
Each service SHALL make each request's span a child of the W3C Trace Context the request's `traceparent` and `tracestate` headers carry, SHALL send the current trace context with each request it makes, and SHALL write the trace and span identifiers of the current span in each log record written while one is current.

#### Scenario: Request with a traceparent
- **WHEN** a client sends a request with the `traceparent` `00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01`
- **THEN** the request's log record has the `trace_id` `4bf92f3577b34da6a3ce929d0e0e4736`, and the request's span is exported in that trace

#### Scenario: Request a service makes
- **WHEN** the LTI tool fetches a learning platform's key set, or the assessment platform starts an attempt at the kernel, within the trace `4bf92f3577b34da6a3ce929d0e0e4736`
- **THEN** the request carries a `traceparent` that names the trace
