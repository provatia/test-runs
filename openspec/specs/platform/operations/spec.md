# platform/operations Specification

## Purpose

Defines how the assessment platform is run: what it depends on, its configuration, migrations, commands, instances, health, shutdown, how it follows the kernel, and what its logs and telemetry hold.

## Requirements

### Requirement: Minimal runtime dependencies
The assessment platform SHALL need, at run time, one PostgreSQL database of its own and a kernel it reaches over HTTP, and nothing else.

#### Scenario: Installation without an object store
- **WHEN** an operator runs the assessment platform with a PostgreSQL database and the kernel's address, and with no object store, mail server, or cache
- **THEN** an examination is held from publication to release

### Requirement: Release image
The assessment platform SHALL be distributed as a container image that runs its executable, serves the staff interface and the candidate interface from files the image holds, and takes its configuration only from its environment variables.

#### Scenario: Installation from the image
- **WHEN** an operator runs the image's migration command against an empty database, creates an organisation and an administrator with the image's commands, and runs the image
- **THEN** the administrator opens the invitation link at the image's address and signs in to the staff interface

### Requirement: Configuration from the environment
The assessment platform SHALL read its configuration from environment variables named `PROVATIA_PLATFORM_` and a suffix, each command only those it uses, and SHALL stop before doing anything, with exit status 2 and a message naming the variable and not its value, when a variable it needs is missing or holds an invalid value.

#### Scenario: Required variable missing
- **WHEN** an operator runs `provatia-platform serve` with the database's URL and without `PROVATIA_PLATFORM_KERNEL_URL`
- **THEN** the command exits with status 2, naming `PROVATIA_PLATFORM_KERNEL_URL`, and the database is unchanged

#### Scenario: Address of the kernel with a path
- **WHEN** an operator runs `provatia-platform serve` with `https://platform.example/kernel/` as the address of the kernel, whose paths a candidate's browser asks for at the root of its origin
- **THEN** the command exits with status 2, naming `PROVATIA_PLATFORM_KERNEL_URL`

### Requirement: Exit status of a command
A command of the assessment platform SHALL exit with status 0 when it did what it was given, with status 2 when it refused and changed nothing, since what it was given or what it found must change before it can succeed, and with status 1 when it failed otherwise, such as at a database or a kernel that does not answer. A refusal or a failure SHALL be written to standard error.

#### Scenario: Refusal and failure of a command
- **WHEN** an operator creates an organisation with a revoked API credential, and then with a working one while the kernel does not answer
- **THEN** the first exits with status 2 and the second with status 1, and there is no organisation

### Requirement: Secrets the assessment platform reads back
The assessment platform SHALL store an organisation's API credential, a two-step verification secret, an access code, a photo, a report key's private part, a start code secret, and a quit password of Safe Exam Browser only encrypted under the key of `PROVATIA_PLATFORM_SECRET_KEY`, 32 bytes written in base64, and `provatia-platform serve` SHALL refuse to start, with exit status 2, when the keys it is given do not decrypt what the database holds.

#### Scenario: Copy of the database
- **WHEN** a person reads every row of the database of an organisation with a published examination whose start code is released and whose quit password is drawn, photos of its candidates, and issued score reports, without the key
- **THEN** no row holds the organisation's API credential, a two-step verification secret, an access code, a photo, the private part of a report key, a start code secret, or a quit password in a form that can be read

#### Scenario: Another key
- **WHEN** an operator runs `provatia-platform serve` with a key other than the one the database's secrets were encrypted under
- **THEN** the command exits with status 2, naming `PROVATIA_PLATFORM_SECRET_KEY` and not its value

### Requirement: Replacement of the key
The assessment platform SHALL also read what is encrypted under the key of `PROVATIA_PLATFORM_SECOND_SECRET_KEY`, and encrypt under that of `PROVATIA_PLATFORM_SECRET_KEY` alone. `provatia-platform replace-key` SHALL encrypt every stored secret again under the latter while instances serve, and SHALL exit with status 0, printing how many it encrypted, once none is left under the second key. Run again, it SHALL go on where it stopped.

#### Scenario: Key replaced while the platform serves
- **WHEN** an instance that seals under the first key and one that seals under the second serve one database, and an operator runs `provatia-platform replace-key`
- **THEN** a candidate enters an access code issued under either key on either instance, during the run and after it, and the command prints the number of secrets it encrypted again, after which no row holds one encrypted under the second key

#### Scenario: Replacement interrupted
- **WHEN** a run of `provatia-platform replace-key` is killed after it encrypted some of the secrets, and the operator runs it again
- **THEN** each access code is still disclosed after the first run, and the second encrypts the rest

#### Scenario: Second key taken away too soon
- **WHEN** an operator starts `provatia-platform serve` with the new key alone before `provatia-platform replace-key` has ended, and again after it
- **THEN** the first start exits with status 2, naming `PROVATIA_PLATFORM_SECRET_KEY`, and the second serves

#### Scenario: Publication repeated across the replacement
- **WHEN** a coordinator publishes an examination with an idempotency key, the key is replaced, and the request is repeated within 24 hours
- **THEN** the examination is answered as it was published

### Requirement: Loss of the key
The assessment platform SHALL record, at the operator's command, the key of `PROVATIA_PLATFORM_SECRET_KEY` in the place of one that is lost, and SHALL then start with it. Under the new key, an organisation SHALL be served again once its API credential is replaced, a staff member SHALL sign in again once their sign-in is reset, an access code, a photo, and a report key SHALL serve again once replaced, and a start code once its secret is drawn again at its first release.

#### Scenario: Installation that goes on under another key
- **WHEN** an operator who has lost the key records another, replaces the API credential of an organisation with a published examination, and resets an administrator's sign-in
- **THEN** the administrator signs in and replaces the access code of an entry, and the candidate who enters the new code is admitted

#### Scenario: Start code after the loss of the key
- **WHEN** an operator who has lost the key records another, and a coordinator then releases the start code of a published examination
- **THEN** the start code is released, and a candidate who types it starts

#### Scenario: Reports after the loss of the key
- **WHEN** an operator who has lost the key records another and rotates the report key of an organisation that issued 300 reports
- **THEN** the 300 reports still verify against the organisation's published keys, and the next report is signed with the new key

### Requirement: Quit password after the loss of the key
Under the key recorded in the place of a lost one, a draft taken in Safe Exam Browser SHALL be given another quit password. A published examination SHALL keep its configuration, whose quit password SHALL be refused with 409 and the code `no_quit_password`.

#### Scenario: Quit passwords sealed under a lost key
- **WHEN** an operator who has lost the key records another, and an invigilator reads the quit passwords of a draft and of a published examination, both taken in Safe Exam Browser
- **THEN** the draft's is another than before, and that of the published examination is refused with 409 and the code `no_quit_password`

### Requirement: Secrets the assessment platform compares
The assessment platform SHALL store the secret of a platform credential and an entry token only as a digest, from which neither can be read.

#### Scenario: Copy of the database without its secrets
- **WHEN** a person reads every row of a database after a platform credential was issued and an access code was accepted
- **THEN** no row holds the platform credential's secret or the entry token, and the digest of each is held

### Requirement: Database migrations
The assessment platform SHALL apply the migrations of its schema through a command of its executable, applying them again SHALL change nothing, and `provatia-platform serve` SHALL refuse to start, with exit status 2, on a database that lacks a migration of its version.

#### Scenario: Migrations applied twice
- **WHEN** an operator runs `provatia-platform migrate` twice on an empty database
- **THEN** both runs exit with status 0 and each migration is recorded once

#### Scenario: Serving without migrating
- **WHEN** an operator runs `provatia-platform serve` on an empty database
- **THEN** the command exits with status 2, naming the migration command

### Requirement: Database over a network
The assessment platform SHALL refuse to start, with exit status 2 and naming the variable, when the URL of its database names a host other than the machine it runs on and states no `sslmode`, so that no connection goes on unencrypted, or trusts any certificate, without the operator having written so.

#### Scenario: Database on another machine
- **WHEN** an operator starts `provatia-platform serve` with a database URL whose host is `db.example` and that states no `sslmode`
- **THEN** it exits with status 2, naming the variable and `sslmode` and not the password, and starts once the URL states `sslmode=verify-full` or `sslmode=disable`

### Requirement: Operator command line
The executable SHALL have commands that create, list, and remove an organisation, replace its API credential, create an administrator, issue a reset link, replace the key secrets are encrypted under, and record another in the place of a lost one, and each command that takes a secret SHALL read it from the first line of standard input and from no argument or environment variable.

#### Scenario: API credential on standard input
- **WHEN** the operator creates an organisation, giving its name as an argument and the API credential on standard input
- **THEN** the organisation is created and the API credential appears in no argument of the process

### Requirement: Stateless instances
Any number of instances of the assessment platform SHALL serve one database, and a request SHALL be answered correctly whichever instance receives it, a waiting request included.

#### Scenario: Admission on another instance
- **WHEN** a candidate's waiting request is open on one instance and an invigilator's admission reaches another
- **THEN** the candidate's request returns the admission within the time `specs/platform/performance` "Admission reaches the waiting candidate" allows

#### Scenario: Close with two instances
- **WHEN** two instances run as an examination's `ends_at` is reached
- **THEN** the examination is closed once, and the log holds one `examination.closed` event

### Requirement: Following the kernel
The assessment platform SHALL follow the event log of each organisation's tenant from a position it stores, and SHALL act on each `attempt.completed`, `result.finalized`, `delivery.closed`, `delivery.rescored`, and `candidate.removed` event exactly once in its effect, whatever instance reads it and however often it is read. No length of what a candidate wrote, of an item, or of the test's document SHALL hold up an event, and with it the later ones of the organisation.

#### Scenario: Stopped while attempts complete
- **WHEN** the assessment platform is stopped for 10 minutes during which 30 attempts are completed, and starts again
- **THEN** the 30 entries become `completed` and the examination has 30 responses to mark for its one essay item

#### Scenario: Event read twice
- **WHEN** two instances read the same `attempt.completed` event
- **THEN** the log holds one `entry.completed` event for the entry

#### Scenario: Long responses to a long item
- **WHEN** a candidate completes an attempt whose responses hold the 4 MiB that the kernel records at most, to an essay item of 65 MiB, whose pictures its document holds, in a test whose document is longer than 2 MiB
- **THEN** the entry is `completed` and its essay is a response to mark, without a number in the test

### Requirement: Kernel events no longer held
When the kernel refuses the stored position, the events after it deleted (`specs/kernel/events` "Events kept for 90 days"), the assessment platform SHALL read the kernel's deliveries and results, complete each completed attempt with its responses to mark and its `result.finalized` event, close each examination whose delivery is closed, ask again for each unfinished erasure, and follow the log from the refusal's position. It SHALL record no `examination.rescored` for a rescoring ended meanwhile.

#### Scenario: Kernel events deleted before they are read
- **WHEN** an attempt is completed and its delivery closed while the assessment platform is stopped, and it starts again once the kernel has deleted the events of both
- **THEN** the entry of the attempt is `completed`, the examination is closed, the log holds one `entry.completed`, one `result.finalized`, and one `examination.closed` event, and an attempt completed later completes its entry

### Requirement: Results revised in events no longer held
Reading again as "Kernel events no longer held" states, the assessment platform SHALL also ask the kernel for the revision of each result it knows to be final, keep the outcomes of each that has a later revision than the one it kept, and compute the ranks of its examination again. It SHALL compute the cohort scores of every closed examination again.

#### Scenario: Score corrected in an event deleted before it is read
- **WHEN** the final score of an attempt is corrected from 4 to 5 while the assessment platform is stopped, and it starts again once the kernel has deleted the event of the correction
- **THEN** the assessment platform keeps the score 5 for the attempt

#### Scenario: Rescoring ended in an event deleted before it is read
- **WHEN** the rescoring of an examination with a `standardised` cohort score ends, and the kernel deletes its events before the assessment platform reads them
- **THEN** every attempt's cohort score is computed again over the new values

### Requirement: Bounded requests to the kernel
Every request the assessment platform makes to the kernel SHALL fail when no connection is made within 10 seconds, or when its response is not read within 30 seconds of sending, beyond the wait a waiting read of the event log asks for.

#### Scenario: Kernel that never answers
- **WHEN** an author imports a package while the kernel accepts the connection and never answers
- **THEN** the assessment platform responds with 503 and `kernel_unavailable` 30 seconds after sending its request

### Requirement: Redirects of the kernel not followed
The assessment platform SHALL follow no redirect that the kernel's address answers a request with, and SHALL treat it as a kernel that did not serve the request, since the address its operator configured is the one trusted with the organisation's API credential and its candidates' data.

#### Scenario: Kernel that redirects
- **WHEN** the kernel's address answers a request with 307 and another address
- **THEN** nothing is sent to the other address, and the request fails

### Requirement: Transfers passed on from the kernel
A package or a file that the assessment platform passes on from the kernel SHALL fail when its head, or the next part of it, does not arrive within 30 seconds. One that the kernel breaks off SHALL reach the client as a broken transfer, and one whose client leaves SHALL end at the kernel too.

#### Scenario: Kernel that falls silent during an export
- **WHEN** an author exports a test, and the kernel sends a part of the package and then nothing for 30 seconds
- **THEN** the response ends before the length it states, and the author's client reports the export as failed

#### Scenario: Kernel that stops during an export
- **WHEN** the kernel closes the connection half-way through a package, whether or not it had stated its length
- **THEN** the connection of the author's client is broken off likewise, and no client takes what it has for the whole package

#### Scenario: Client that leaves during an export
- **WHEN** an author's browser leaves once it has a part of a package
- **THEN** the kernel's request ends within 10 seconds

### Requirement: Health reporting
The assessment platform SHALL serve two endpoints that take no credential: `/health/live`, which answers 200 while the process runs, and `/health/ready`, which answers 200 when the instance reads from its database within 1 second, and 503 otherwise and from a termination signal on, while the instance still accepts requests for 5 seconds.

#### Scenario: Database unreachable
- **WHEN** the database becomes unreachable
- **THEN** `/health/ready` answers 503 and `/health/live` still answers 200

#### Scenario: Kernel unreachable
- **WHEN** the kernel becomes unreachable and the database is reachable
- **THEN** `/health/ready` answers 200, so that staff members can still sign in

### Requirement: Stopping
After the 5 seconds "Health reporting" gives, the assessment platform SHALL stop accepting connections, answer each waiting request with the state it has, let the requests in progress finish within 20 seconds, as the kernel's "Graceful shutdown" in `specs/kernel/operations` does, stop following event logs, and exit with status 0.

#### Scenario: Termination with waiting candidates
- **WHEN** a termination signal reaches an instance on which 200 candidates' waiting requests are open
- **THEN** each request is answered with the entry still `waiting`, and the instance exits with status 0 within 25 seconds of the signal

### Requirement: Expired records
The assessment platform SHALL delete each entry token, staff session, device cookie, invitation link, reset link, and idempotency key within 1 hour of its expiry or the end of its window, and each event within 1 hour of the end of the 90 days `specs/platform/events` "Events kept for 90 days" gives it, and SHALL NOT make a request wait for the deletion of a row the request does not use.

#### Scenario: Expired records deleted
- **WHEN** the database holds an entry token expired 2 hours ago and one that expires in 2 hours, and the assessment platform deletes what has expired
- **THEN** the first is deleted and the second is kept

#### Scenario: Old events deleted
- **WHEN** an organisation has 1,100 events recorded 90 days and 1 minute ago, 2 recorded 89 days ago, and audit records of 10 years ago, and the assessment platform deletes what has expired
- **THEN** the 1,100 are deleted, and the 2 and every audit record are kept

### Requirement: Background work through a database failure
Work that no request triggers, queued or of following the kernel, SHALL be tried again until it succeeds, each failure logged but one tried again at once with a connection and a credential read anew and those of "Work of a suspended organisation" (`specs/platform/organisations`), and SHALL NOT be held up by another organisation's that fails. A database server that is gone without closing its connections SHALL hold it up for at most 2 minutes once another answers in its place.

#### Scenario: Database server replaced
- **WHEN** the connections on which an instance claims queued work and follows a kernel event log are lost without being closed, and the database answers on new connections
- **THEN** the instance processes the work and follows the log within 2 minutes

### Requirement: Requests through a database failure
A request whose database server is gone SHALL be answered with 503 and `temporarily_unavailable` within 1 minute, and the instance SHALL serve requests again within 1 minute once another server answers in its place. A request that waits for a change SHALL NOT be ended so.

#### Scenario: Database server gone during requests
- **WHEN** the server is gone while every connection of an instance serves a request, and the database answers on new connections
- **THEN** each request is answered with 503 and `temporarily_unavailable`, and the instance then serves the next

#### Scenario: Database server stopped during requests
- **WHEN** the server ends the connection of a request it serves, as it does when it stops, and answers on new connections
- **THEN** the request is answered with 503 and `temporarily_unavailable`, and the instance then serves the next

#### Scenario: Database server gone between requests
- **WHEN** the server is gone while no connection of an instance serves a request, and the database answers on new connections
- **THEN** the next request is served

### Requirement: Version of a release
The assessment platform's executable SHALL print its name and the version of its release when it is run with `--version`, and SHALL name that version in the log record it writes once it listens, so that an operator can tell which release an instance runs.

#### Scenario: Version of a running instance
- **WHEN** an operator runs `provatia-platform --version`, and starts `provatia-platform serve`
- **THEN** the command prints the version and exits with status 0, and the instance's record `listening` names the same version

### Requirement: Log contents
The assessment platform's log SHALL be structured records, each request's naming the refusal's code and the staff member, platform credential, or entry it came from. It SHALL NOT contain a password, an invitation or reset link, a one-time password or its secret, a staff session, a device cookie, a platform credential, an API credential, an access code, an entry token, a candidate session token, or a candidate's name or reference.

#### Scenario: Examination logged at every level
- **WHEN** the candidate "Budi Santoso", reference `2027-0042`, enters an access code, is admitted by a platform credential, and completes an attempt, and the assessment platform logs each step at every level
- **THEN** no log record contains the access code, the secret of the platform credential, the organisation's API credential, the entry token, the candidate session token, "Budi Santoso", or `2027-0042`

#### Scenario: Who was refused
- **WHEN** a marker asks for the staff members, and a platform credential without the scope `candidates:read` for the candidates
- **THEN** the records of the two requests hold the refusals' codes, and the identifiers of the marker and of the credential

### Requirement: Telemetry
The assessment platform SHALL export, to the OpenTelemetry endpoint its configuration sets, if any, each request's span and duration, its requests to the kernel by outcome, its sign-ins by outcome, the failures of the work that no request triggers by kind of work, the number of entries waiting, the share of its database connections in use, and how far behind each kernel event log it reads.

#### Scenario: Telemetry exported
- **WHEN** the assessment platform exports to a collector, a sign-in is not accepted, and an invigilator admits one of three waiting entries
- **THEN** the collector receives the sign-in counted as refused, and the gauge of entries waiting at 2

#### Scenario: Queued work that fails
- **WHEN** the processing of an organisation's publications fails once
- **THEN** the collector receives one failure of the kind `publications`

#### Scenario: Database connections in use
- **WHEN** 4 connections of an instance's pool of 10 are in use
- **THEN** the collector receives the share of its connections in use as 0.4

### Requirement: Trace context
The assessment platform SHALL make each request's span a child of the W3C Trace Context the request carries and send the current trace context with each request to the kernel.

#### Scenario: Trace reaches the kernel
- **WHEN** a candidate's Start arrives with the `traceparent` `00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01`
- **THEN** the assessment platform's request to the kernel that starts the attempt carries a `traceparent` with the trace identifier `4bf92f3577b34da6a3ce929d0e0e4736`

### Requirement: Local start with the assessment platform
The local start of `specs/kernel/operations` "Local start in one command" SHALL also start the assessment platform with an organisation bound to its tenant, and SHALL print the staff interface's address and an administrator's invitation link.

#### Scenario: First run
- **WHEN** a developer runs the local start on a clean machine and opens the printed invitation link
- **THEN** the developer sets a password, enrols in two-step verification, and sees the sample content in the item bank

### Requirement: Files of the interfaces
The assessment platform SHALL send a script or a stylesheet of its interfaces as a copy compressed when the interface was built, with Brotli or else gzip, to a browser that accepts the coding. It SHALL let a browser keep a file whose name is derived from its content for a year without asking for it again, SHALL have a browser ask whether any other file changed before each use, and SHALL answer 404 for a file of that kind it does not hold.

#### Scenario: First load of an interface
- **WHEN** a browser that accepts Brotli and gzip loads the staff interface for the first time
- **THEN** each script and stylesheet arrives compressed with Brotli

#### Scenario: Interface loaded again
- **WHEN** the browser loads the staff interface again on the next day, after no new release
- **THEN** it asks whether the page changed, and asks for no script whose name is derived from its content

#### Scenario: File of an earlier release
- **WHEN** a page open since an earlier release asks for a script that the release installed since does not hold
- **THEN** the assessment platform answers 404, with no page in the script's place and no instruction to keep the answer

### Requirement: Password requests of one address
The proxy that an installation runs in front of its services SHALL answer 429 to the requests by which a password is given or set that one address makes beyond 60 at once and 2 a second after them, and SHALL count no request of a candidate among them.

#### Scenario: Flood of sign-ins
- **WHEN** one address sends 500 sign-ins within 10 seconds, and then 60 access codes at once, and another address 60 sign-ins at once
- **THEN** at least 400 of the 500 sign-ins are answered 429, and none of the access codes and of the other address's sign-ins is

#### Scenario: Staff of one school
- **WHEN** 60 staff members sign in from one address within the same second
- **THEN** none of them is answered 429

### Requirement: Page while a service is away
Where a service does not answer, the proxy that an installation runs in front of it SHALL answer with a page in English and Indonesian that says to reload it in a minute, and that answers wait on the device. It SHALL pass on a service's own answer as it is.

#### Scenario: Assessment platform stopped for its migration
- **WHEN** a candidate opens their examination while the assessment platform is stopped
- **THEN** they read, in both languages, to reload the page in a minute and that answers already given wait on their device

#### Scenario: Refusal of a service that cannot reach its database
- **WHEN** the kernel answers 503 because its database cannot be reached
- **THEN** the client receives the kernel's problem document
