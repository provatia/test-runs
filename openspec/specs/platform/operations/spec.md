# platform/operations Specification

## Purpose

Defines how the assessment platform is run beside what every service does (`specs/services/operations`): what it depends on, its commands, its instances, how it follows the kernel, and what its logs and telemetry hold.

## Requirements

### Requirement: Minimal runtime dependencies
The assessment platform SHALL need, at run time, one PostgreSQL database of its own and a kernel it reaches over HTTP, and nothing else.

#### Scenario: Installation without an object store
- **WHEN** an operator runs the assessment platform with a PostgreSQL database and the kernel's address, and with no object store, mail server, or cache
- **THEN** an examination is held from publication to release

### Requirement: Loss of the key
The assessment platform SHALL record, at the operator's command, the key of `PROVATIA_PLATFORM_SECRET_KEY` in the place of one that is lost, SHALL draw each access code anew, and SHALL then start with it. Under the new key, an organisation SHALL be served again once its API credential is replaced, a staff member SHALL sign in again once their sign-in is reset, a photo and a report key SHALL serve again once replaced, and a start code once its secret is drawn again at its first release.

#### Scenario: Installation that goes on under another key
- **WHEN** an operator who has lost the key records another, replaces the API credential of an organisation with a published examination, and resets an administrator's sign-in
- **THEN** the administrator signs in and reads the new access code of each entry, and a candidate who enters theirs is admitted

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
- **THEN** the draft's is another than before, so that its publication is refused until the Browser Exam Keys of its new configuration are listed, and that of the published examination is refused with 409 and the code `no_quit_password`

### Requirement: Photos after the loss of the key
The command that records a key in the place of a lost one SHALL delete the photos that only the lost key opens, and print how many, so that a candidate record says that it holds a photo only where one can be shown.

#### Scenario: Photos sealed under a lost key
- **WHEN** an operator who has lost the key records another, in an installation where one candidate record holds a photo sealed under the lost key, and one a photo sealed under the other
- **THEN** the command prints that 1 photo was deleted, and the second candidate record alone is returned as holding a photo

### Requirement: Secrets the assessment platform compares
The assessment platform SHALL store the secret of a platform credential and an entry token only as a digest, from which neither can be read.

#### Scenario: Copy of the database without its secrets
- **WHEN** a person reads every row of a database after a platform credential was issued and an access code was accepted
- **THEN** no row holds the platform credential's secret or the entry token, and the digest of each is held

### Requirement: Operator command line
What an operator does to the assessment platform, such as creating an organisation, SHALL be a command of its executable, run on the host without a staff session. A command that takes an API credential SHALL read it from the first line of standard input, and from no argument or environment variable.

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

### Requirement: One clock for every instance
The assessment platform's clock SHALL be that of its database, which every instance reads, so that what it times begins, ends, and is deleted at one moment, and is recorded in one order, whichever instance acts.

#### Scenario: Retention on a computer whose clock is ahead
- **WHEN** closed examinations and photos are kept for 90 days, an examination was closed and a photo stored 89 days and 12 hours ago, and an instance whose computer's clock is a day ahead of the database's looks for what to delete
- **THEN** both are kept

#### Scenario: Admission on a computer whose clock is ahead
- **WHEN** an examination opens in 30 minutes by the database's clock, and a candidate enters through an instance whose computer's clock is an hour ahead
- **THEN** the entry is refused with the time at which the examination opens

#### Scenario: Audit record of a computer whose clock is ahead
- **WHEN** a staff member changes an examination through an instance whose computer's clock is a day ahead of the database's
- **THEN** the audit trail gives the change the database's time, and lists it before what is changed later through any other instance

### Requirement: Readiness without the kernel
An instance of the assessment platform SHALL be ready while its database answers, whether or not the kernel does.

#### Scenario: Kernel unreachable
- **WHEN** the kernel becomes unreachable and the database is reachable
- **THEN** `/health/ready` answers 200, so that staff members can still sign in

### Requirement: Paths without an endpoint
A path under `/v1` or `/health` at which the assessment platform serves no endpoint SHALL answer 404, and never the page of the staff interface, which every other path shows.

#### Scenario: Health asked at a mistyped path
- **WHEN** an operator's monitor asks `/health` instead of `/health/ready`
- **THEN** the assessment platform answers 404, and the monitor reports it

### Requirement: Following the kernel
The assessment platform SHALL follow the event log of each organisation's tenant from a position it stores, and SHALL act on each `attempt.completed`, `result.finalized`, `result.revised`, `delivery.closed`, `delivery.deleted`, `delivery.rescored`, and `candidate.removed` event exactly once in its effect, whatever instance reads it and however often. No length of a response, an item, or a test, and no attempt or delivery that the kernel no longer holds, SHALL hold up the events after it.

#### Scenario: Stopped while attempts complete
- **WHEN** the assessment platform is stopped for 10 minutes during which 30 attempts are completed, and starts again
- **THEN** the 30 entries become `completed` and the examination has 30 responses to mark for its one essay item

#### Scenario: Event read twice
- **WHEN** two instances read the same `attempt.completed` event
- **THEN** the log holds one `entry.completed` event for the entry

#### Scenario: Long responses to a long item
- **WHEN** a candidate completes an attempt whose responses hold the 4 MiB that the kernel records at most, to an essay item of 65 MiB, whose pictures its document holds, in a test whose document is longer than 2 MiB
- **THEN** the entry is `completed` and its essay is a response to mark, without a number in the test

#### Scenario: Delivery deleted by another client
- **WHEN** another client of the tenant deletes the delivery of an examination, and the assessment platform then reads that the delivery was rescored and closed and that an attempt was completed
- **THEN** the examination is closed, and the entry of the attempt is `completed`

### Requirement: Read of events that fails
The assessment platform SHALL repeat a read of an organisation's events that fails, or whose answer it cannot read, until it succeeds, after a wait that grows to 30 seconds, SHALL pass over no event, and SHALL apply the events of every other organisation meanwhile.

#### Scenario: Page of events that cannot be read
- **WHEN** the kernel answers each read of one organisation's events with half a page, and that of another organisation's with a whole one
- **THEN** the events of the second are applied, and the page of the first is asked for again

### Requirement: Kernel events no longer held
When the kernel refuses the stored position, the events after it deleted (`specs/kernel/events` "Events kept for 90 days"), the assessment platform SHALL read the kernel's deliveries and results, complete each completed attempt with its responses to mark and its `result.finalized` event, close each examination whose delivery is closed or deleted, ask again for each unfinished erasure, and follow the log from the refusal's position.

#### Scenario: Kernel events deleted before they are read
- **WHEN** an attempt is completed and its delivery closed while the assessment platform is stopped, and it starts again once the kernel has deleted the events of both
- **THEN** the entry of the attempt is `completed`, the examination is closed, the log holds one `entry.completed`, one `result.finalized`, and one `examination.closed` event, and an attempt completed later completes its entry

### Requirement: Results revised in events no longer held
Reading again as "Kernel events no longer held" states, the assessment platform SHALL also ask the kernel for the revision of each result it knows to be final, keep the outcomes of each that has a later revision than the one it kept, and compute the ranks of its examination again. Rescorings of an examination that ended meanwhile SHALL have the effects of one end: its cohort scores are computed again, and one `examination.rescored` is recorded.

#### Scenario: Score corrected in an event deleted before it is read
- **WHEN** the final score of an attempt is corrected from 4 to 5 while the assessment platform is stopped, and it starts again once the kernel has deleted the event of the correction
- **THEN** the assessment platform keeps the score 5 for the attempt

#### Scenario: Rescoring ended in an event deleted before it is read
- **WHEN** the rescoring of an examination with a `standardised` cohort score ends, and the kernel deletes its events before the assessment platform reads them
- **THEN** every attempt's cohort score is computed again over the new values, and the log holds one `examination.rescored`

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

### Requirement: Work due on one resource
Where queued work is due on several resources of an organisation, one that the kernel refuses, or fails on, SHALL hold up none of the others. It SHALL be logged by its identifier, be counted as a failure of its kind of work, and be tried again. Where the kernel refuses the organisation's API credential, or does not serve, the work SHALL end with the first resource as one failure, and be tried again whole.

#### Scenario: One resource the kernel fails on
- **WHEN** work is due on two resources of an organisation, and the kernel answers what it is asked of the first with 500
- **THEN** the work on the second is done, that on the first is tried again, and the collector receives one failure of its kind

#### Scenario: Credential refused while work is due
- **WHEN** work is due on two resources of an organisation, and the kernel refuses its API credential with 401 when it is asked of the first
- **THEN** the kernel is asked nothing of the second, and the work on both stays due

### Requirement: Log contents
The assessment platform's log SHALL NOT contain a password, an invitation or reset link, a one-time password or its secret, a staff session, a device cookie, a platform credential, an API credential, an access code, an entry token, a candidate session token, or a candidate's name or reference.

#### Scenario: Examination logged at every level
- **WHEN** the candidate "Budi Santoso", reference `2027-0042`, enters an access code, is admitted by a platform credential, and completes an attempt, and the assessment platform logs each step at every level
- **THEN** no log record contains the access code, the secret of the platform credential, the organisation's API credential, the entry token, the candidate session token, "Budi Santoso", or `2027-0042`

### Requirement: Metrics of the assessment platform
The assessment platform SHALL export its requests to the kernel by outcome, its sign-ins by outcome, the failures of its queued work by kind, as `queued_work` where no work can be claimed, and how far behind each kernel event log it reads, which grows from the first failure on for a log it has not read since it started. It SHALL log at the level `error` that a database which answers does not let it read its organisations, since no metric tells of that.

#### Scenario: Telemetry exported
- **WHEN** the assessment platform exports to a collector, a sign-in is not accepted, and a read of an organisation's event log returns events
- **THEN** the collector receives the sign-in counted as refused, and how far behind that log the assessment platform is, in seconds

#### Scenario: Event log unread since the start
- **WHEN** the assessment platform starts after an organisation's API credential was revoked in the kernel
- **THEN** the collector receives how far behind that organisation's event log it is, and the value grows until the log is read or the organisation is removed

#### Scenario: Queued work that fails
- **WHEN** the processing of an organisation's publications fails once
- **THEN** the collector receives one failure of the kind `publications`

#### Scenario: Rights lost in a restore
- **WHEN** the assessment platform starts on a database restored without the rights of its directory role to the queued work and the organisations
- **THEN** the collector receives failures of `queued_work`, and the log holds a record of the level `error` for the organisations

### Requirement: Local start with the assessment platform
The local start of `specs/kernel/operations` "Local start in one command" SHALL also start the assessment platform with an organisation bound to its tenant, and SHALL print the staff interface's address and an administrator's invitation link.

#### Scenario: First run
- **WHEN** a developer runs the local start on a clean machine and opens the printed invitation link
- **THEN** the developer sets a password, enrols in two-step verification, and sees the sample content in the item bank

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

#### Scenario: Assessment platform that is away
- **WHEN** a candidate opens their examination while the assessment platform is stopped
- **THEN** they read, in both languages, to reload the page in a minute and that answers already given wait on their device

#### Scenario: Refusal of a service that cannot reach its database
- **WHEN** the kernel answers 503 because its database cannot be reached
- **THEN** the client receives the kernel's problem document
