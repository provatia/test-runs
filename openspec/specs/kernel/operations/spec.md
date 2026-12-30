# kernel/operations Specification

## Purpose

Defines how the kernel is run beside what every service does (`specs/services/operations`): dependencies, storage, tenant distribution, upgrades, readiness, what its logs and telemetry hold, and administration.

## Requirements

### Requirement: Minimal runtime dependencies
The kernel SHALL run as a single executable whose only required external dependencies are PostgreSQL and an object store.

#### Scenario: Fresh installation
- **WHEN** an operator provides a PostgreSQL database and an object store, applies migrations, and starts the kernel
- **THEN** the kernel starts and serves every endpoint

### Requirement: Object store choice
The kernel SHALL store binary content in either an S3-compatible object store or a local filesystem directory, selected by configuration, and the HTTP API SHALL behave identically with both.

#### Scenario: Filesystem storage
- **WHEN** the kernel is configured with a filesystem directory as its object store
- **THEN** assets, packages, and candidate files are stored and retrieved through the API exactly as with an S3-compatible store

### Requirement: Object store collection
The kernel SHALL write each object under a key of its own, and commit the row that names it within 15 minutes of starting to write it, or 32 for a candidate file, or commit nothing and refuse with 503 and `temporarily_unavailable`. The first collection to begin 1 hour or more after an object's last write SHALL remove it when no stored row names it, and never one a request writes meanwhile; the 28 minutes past the 32, chosen, cover a late commit and clock skew.

#### Scenario: Import whose commit failed
- **WHEN** an import stores the bytes of a new asset and its transaction fails to commit
- **THEN** a collection that begins within 1 hour of the write leaves the object, one that begins later removes it, and the objects of stored assets stay

#### Scenario: Same bytes stored again during collection
- **WHEN** an import stores bytes identical to those of an object that no row names while the kernel removes that object
- **THEN** the import's asset is served with its bytes once the removal has ended

#### Scenario: Abandoned staged upload
- **WHEN** a kernel instance stops after it has staged an asset's body and before it keeps or removes the staged bytes
- **THEN** the first collection that begins 1 hour or more after they were last written removes the staged bytes

### Requirement: Collection across tenants and instances
A tenant whose objects cannot be collected SHALL NOT keep the objects of other tenants from being removed, and the installation SHALL collect the object store once a day whatever its number of instances.

#### Scenario: Collection past a tenant whose database fails
- **WHEN** the objects of one tenant cannot be collected, as when the directory places it on a database that is not configured, and another tenant holds an object no row names, last written 1 hour ago
- **THEN** the other tenant's object is removed

#### Scenario: Collection by several instances
- **WHEN** two kernel instances run against one installation, and one has collected the object store less than 24 hours ago
- **THEN** neither collects it again until 24 hours have passed since that collection ended

### Requirement: Expired records
The kernel SHALL delete each idempotency key within 1 hour of the end of its window ("Idempotency window" in `specs/services/api-conventions`), each candidate session token within 1 hour of its expiry, and each event within 2 hours of the end of the 90 days `specs/kernel/events` "Events kept for 90 days" gives it, and SHALL NOT make a request wait for the deletion of a row the request does not use.

#### Scenario: Expired records deleted
- **WHEN** a tenant holds an idempotency key first used 25 hours ago, one first used 23 hours ago, and an expired candidate session token, and the kernel deletes what has expired
- **THEN** the key of 25 hours ago and the token are deleted, and the key of 23 hours ago is kept

#### Scenario: Old events deleted
- **WHEN** a tenant holds 1,100 events recorded 90 days and 1 minute ago and 1 recorded an hour later, and the kernel deletes what has expired
- **THEN** the 1,100 are deleted, and the later one is kept

#### Scenario: Deletion by an instance whose computer's clock is ahead
- **WHEN** a candidate session token was issued a moment ago for 12 hours, the clock of an instance's computer is 13 hours ahead of the database's, and that instance deletes what has expired
- **THEN** the token is kept

### Requirement: Deletion past a failing database
A database whose rows cannot be deleted SHALL NOT keep the rows of other databases from being deleted.

#### Scenario: Expiry past a database that fails
- **WHEN** one configured database does not answer while the kernel deletes what has expired, and another holds an expired candidate session token
- **THEN** the token is deleted

### Requirement: Failing background work
A queued row of background work, a deadline, the end of a delivery, a bulk job, or a call to a CAT engine, whose processing fails for a cause of the kernel's, such as stored state it cannot read, SHALL be processed again 1 second after its first failure in a row, then after twice the last wait, up to 4 minutes, and SHALL NOT hold up the rows that have not failed. Each failure SHALL be logged as a warning, with the failures in a row. For an engine that fails, see `specs/kernel/adaptive-delivery`.

#### Scenario: Deadline whose processing keeps failing
- **WHEN** the processing of an attempt's deadline has failed three times in a row
- **THEN** the deadline is claimed again 4 seconds after the third failure

#### Scenario: Deadline that has failed for minutes
- **WHEN** the processing of an attempt's deadline has failed nine times in a row
- **THEN** the deadline is claimed again 4 minutes after the ninth failure, and the log holds a warning that counts 9 failures in a row and names the attempt as the API does

#### Scenario: Time limit beside 5,000 that keep failing
- **WHEN** the deadlines of 5,000 attempts of one tenant keep failing, and an attempt of another tenant on the same database has reached its maximum time since, its candidate idle
- **THEN** the attempt is completed before the 5,000 are tried again

### Requirement: Database server lost without closing
A database server that is gone without closing its connections SHALL hold up the deadlines and the ends of deliveries for at most 1 minute once another answers in its place.

#### Scenario: Deadline after the database server was replaced
- **WHEN** the connection on which an instance applies a deadline is lost without being closed, and the database answers on new connections
- **THEN** the instance applies the deadline within 1 minute

### Requirement: Unfinished uploads
The parts of an upload that was never completed, as when the instance receiving it stopped, SHALL be removed: by the first collection that begins 1 hour or more after their last write, in a filesystem object store, and by the bucket's lifecycle rule, which an installation configures to abort a multipart upload not completed within 1 day, in an S3-compatible one.

#### Scenario: Upload part left in a directory
- **WHEN** a kernel instance stops while it receives an asset's body into a filesystem object store, leaving a part of the upload
- **THEN** the first collection that begins 1 hour or more after it was last written removes the part

### Requirement: Stateless instances
Any number of kernel instances SHALL run against the same databases and object store, each able to serve any request. With a filesystem object store, every instance SHALL use the same directory.

#### Scenario: Attempt served by two instances
- **WHEN** consecutive requests of one attempt are served by different instances
- **THEN** the attempt behaves exactly as if one instance had served them all

### Requirement: Tenant distribution
The kernel SHALL run with one or several databases, each tenant's data wholly within one, with no operation that reads or writes tenant data in more than one database. A request of a tenant that the instance has served before SHALL need no database but the tenant's own. Background work SHALL cover every configured database.

#### Scenario: Two databases
- **WHEN** two tenants are placed on different databases and both run a delivery
- **THEN** every statement that reads or writes a tenant's data is sent to that tenant's database only

#### Scenario: Database of other tenants lost
- **WHEN** an instance has served a tenant on the database `eu_2`, the database `main` stops answering, and a client of the tenant then lists its content
- **THEN** the instance answers with the list, as it does for a tenant on `main` while `eu_2` does not answer

#### Scenario: Deadline on the second database
- **WHEN** an attempt of a tenant on the database `eu_2` reaches its maximum time while its candidate is idle
- **THEN** the attempt is completed, as one on the database `main` would be

### Requirement: Schema of another release
Every command but `migrate` SHALL refuse to run while any configured database lacks a migration of the release ("Migrations by a command" in `specs/services/operations`), or holds a migration of a later release that does not declare the kernel's release compatible.

#### Scenario: Migration lacking in one of two databases
- **WHEN** `provatia-kernel tenant list` runs with two databases, of which the second lacks a migration of the release, but holds those after it
- **THEN** it exits with status 2, naming that database, the migration, and `provatia-kernel migrate`, and applies nothing

#### Scenario: Later migration not declared compatible
- **WHEN** `provatia-kernel serve` runs with a database migrated by a later release, one of whose migrations does not declare the kernel's release compatible
- **THEN** it exits with status 2, naming that migration

### Requirement: Upgrades without interrupting attempts
Instances of two consecutive releases SHALL serve the same attempts interchangeably against the newer release's schema, so that an installation is upgraded by migrating the database and replacing instances one at a time while attempts are open. An attempt opened before an upgrade SHALL continue with the content, order, and values the candidate was already shown.

#### Scenario: Rolling upgrade during an examination
- **WHEN** the database is migrated and instances are replaced one by one while attempts are open
- **THEN** no candidate request fails, no response is lost, and no candidate's presented items change

#### Scenario: Installation by Compose upgraded during an examination
- **WHEN** an installation published by its proxy on one host is upgraded by its command while 20 candidates answer
- **THEN** no request of a candidate to the kernel fails, and each attempt ends with the answer acknowledged last

#### Scenario: New kernel that does not become ready
- **WHEN** the new kernel of that upgrade ends as soon as it starts
- **THEN** the command removes it, the earlier kernel serves, and the candidates go on answering

### Requirement: Readiness of the kernel
An instance SHALL serve only once each of its databases has answered it, and its object store holds the object named after the installation, which the first instance stored and a copy of the store brings along. It SHALL end and say why otherwise, so that an instance with a wrong address, or on a host where the shared directory is not mounted, leaves the others serving. One that serves SHALL write nothing to a directory that has lost that object.

#### Scenario: Object store unreachable
- **WHEN** an instance starts, and nothing answers at the address of its object store
- **THEN** it ends with status 1 and names the address

#### Scenario: Bucket missing
- **WHEN** an instance starts, and the service of the object store answers and has no bucket of the configured name
- **THEN** it ends with status 1 and names the bucket

#### Scenario: Database missing
- **WHEN** an instance starts, and the server of its database answers and has no database of the configured name
- **THEN** it ends with status 1 and names the database

#### Scenario: Directory not mounted
- **WHEN** an instance starts on a second host, whose directory for the object store is there, and empty, since nothing is mounted on it
- **THEN** it ends with status 1, names the directory and the object that it lacks, and stores nothing there

#### Scenario: Directory no longer mounted
- **WHEN** the directory of the object store is unmounted while an instance serves, and a client reads one asset and uploads another
- **THEN** both are answered 503 with `temporarily_unavailable`, and nothing is stored under the mount point; once the directory is mounted again, the instance serves the one and stores the other

#### Scenario: First instances of an installation
- **WHEN** three instances of a new installation start at once, with one object store
- **THEN** each serves, and the store holds one object named after the installation

### Requirement: Loss of the object store
The loss of the object store SHALL take no instance out of service ("Health reporting" in `specs/services/operations`), and a candidate SHALL go on answering. A request that reads or stores an asset or a file SHALL be refused with 503 and `temporarily_unavailable`: within 10 seconds when the store does not begin to answer a read, within 11 minutes when it falls silent as it takes a candidate's file, and within 3 minutes otherwise, so that an import soon leaves its turn to the next.

#### Scenario: Object store lost during an attempt
- **WHEN** the object store stops answering during an attempt
- **THEN** the candidate's save, submission, next item, and end are answered, and `/health/ready` answers 200

#### Scenario: Image while the object store is silent
- **WHEN** a browser asks for an image of an item, and the object store takes the request and does not answer it
- **THEN** the kernel answers after 10 seconds with 503, `temporarily_unavailable`, and `Retry-After: 1`

#### Scenario: Import while the object store is silent
- **WHEN** an import stores an asset, and the object store takes the request and does not answer it
- **THEN** the kernel gives the request up after 2 minutes, and answers 503 with `temporarily_unavailable`

#### Scenario: Adaptive delivery without the object store
- **WHEN** the directory of the object store is unmounted, and a client creates a delivery of a test with one adaptive section
- **THEN** the request is answered 503 with `temporarily_unavailable`, and no section is created on the CAT engine; once the directory is mounted again, the same request creates the delivery

### Requirement: Logs and telemetry contents
Logs, metrics, and traces SHALL NOT contain a request's path, which can hold a signed grant; an API credential's secret; a candidate session token; CAT engine credentials; a candidate identifier; a candidate's responses, comments, or files; a PNP document; or content bodies.

#### Scenario: Authenticated request
- **WHEN** an authenticated request is processed
- **THEN** its log record holds the route it matched and the tenant identifier, and neither its path nor the credential secret

#### Scenario: Trace of a response save
- **WHEN** the trace of a response save is inspected
- **THEN** it identifies the tenant and attempt and contains neither the response value nor the candidate identifier

#### Scenario: Start with a PNP document
- **WHEN** a client starts an attempt with a PNP document that activates `spoken` at initialisation
- **THEN** neither the log records nor the trace of the request contain any part of the PNP document

### Requirement: Operational metrics
The kernel SHALL report request rate, errors, and latency per operation; attempts in progress; overdue attempts, whose deadline, such as the end of a maximum time or of a break, has passed and is not yet applied; failed CAT engine calls; and for each active tenant whose event log a client follows, the largest lag of such a client: the seconds since the first event was recorded that an API credential neither revoked nor expired has not read, and 0 once each has read all.

#### Scenario: Request metrics
- **WHEN** a candidate makes 10 saves and 2 of them are refused
- **THEN** the metrics of the save operation count 10 requests and 2 errors, and its latency histogram holds 10 values, in buckets from 5 ms to 10 s

#### Scenario: Attempts in progress
- **WHEN** 1,000 attempts are in progress
- **THEN** the attempts-in-progress metric reports 1,000

#### Scenario: CAT engine calls
- **WHEN** a CAT engine has failed 3 calls for one attempt's stage and the call is still being retried
- **THEN** the metric of failed CAT engine calls reports 3

#### Scenario: Overdue attempts
- **WHEN** the maximum time of 2 attempts has elapsed and neither is completed
- **THEN** the overdue-attempts metric reports 2

#### Scenario: Event log lag
- **WHEN** of two clients following the event log of a tenant one has read every event, and the other none of the last 5, the first of which was recorded an hour ago
- **THEN** the lag metric reports 3,600 seconds for that tenant, and more as time goes on

#### Scenario: Lag of a filtered read
- **WHEN** a client following the event log, the only one of its tenant, reads only events of a type none of the 5 events recorded after its position has
- **THEN** the read answers no event and the position of the last of the 5, and the lag metric reports 0 seconds for that client's tenant

#### Scenario: Lag of an expired credential
- **WHEN** the only API credential of a tenant that read its event log has expired, and 5 events are recorded after the last position it read
- **THEN** the lag metric reports nothing for that tenant

#### Scenario: Lag of a suspended tenant
- **WHEN** a tenant is suspended whose client has not read the last 5 events of its log
- **THEN** the lag metric reports nothing for that tenant

### Requirement: Count of unusable stored data
The kernel SHALL report how often it could not use data it had stored, by the kind of data.

#### Scenario: Stored data that cannot be used
- **WHEN** a candidate requests the item of an attempt whose stored test session the kernel cannot restore
- **THEN** the kernel answers 500, and the metric of unusable stored data counts 1 for the kind `attempt`

### Requirement: Count of failing background work
The kernel SHALL report the failures of background work by its queue: those of a row's processing, and those of a claim, without which no row of the queue is processed.

#### Scenario: Queue whose rows cannot be claimed
- **WHEN** the processing of an attempt's deadline fails, and the kernel's role has lost the right to claim bulk jobs
- **THEN** the metric of failures counts the one for the queue `attempt_deadlines` and the other for `bulk_jobs`

### Requirement: Operator command line
The kernel's executable SHALL provide commands, run on the host, that create, list, suspend, reinstate, and delete tenants, read the use of each, and issue, list, and revoke their API credentials. No endpoint of the HTTP API SHALL do any of it.

#### Scenario: Bootstrapping a tenant
- **WHEN** an operator creates a tenant and issues an API credential for it from the command line
- **THEN** that API credential authenticates requests to the HTTP API for that tenant

#### Scenario: Tenants listed from the command line
- **WHEN** an operator creates two tenants, each on a database of its own, suspends one, and lists the tenants
- **THEN** the command prints both, oldest first, each with its identifier, name, database, and state

### Requirement: Loss of the key of CAT engine credentials
The kernel SHALL record, at the operator's command `provatia-kernel replace-lost-key`, the key of `PROVATIA_CAT_CREDENTIAL_KEY` in the place of one that is lost, SHALL print how many CAT engines need their credentials anew, with the tenant, the delivery, and the engine reference of each, and SHALL then start with the new key. An engine whose sections of the delivery have all ended, or whose delivery was deleted, needs none.

#### Scenario: Kernel that goes on under another key
- **WHEN** a candidate is at the first stage of an adaptive section, the operator, who has lost the key, records another and starts the kernel, the candidate submits the stage, and a client then gives the delivery its CAT engine credentials anew
- **THEN** the command prints that 1 CAT engine needs its credentials anew, and names it with its tenant and its delivery, the candidate receives the next stage, and the command, run again, prints 0

### Requirement: Start without a key
The kernel SHALL start without `PROVATIA_CAT_CREDENTIAL_KEY` while each adaptive section it created on a CAT engine has ended, and SHALL refuse otherwise with exit status 2, naming the variable.

#### Scenario: Key left out of the configuration
- **WHEN** an operator starts the kernel without the key while a delivery with an adaptive section is open, and again once that delivery is closed and its section ended
- **THEN** the first start exits with status 2, naming `PROVATIA_CAT_CREDENTIAL_KEY`, and the second serves

### Requirement: Local start in one command
The kernel SHALL provide one documented command that starts a complete local installation with a tenant, an API credential, sample content covering every standard interaction, and an example host page that runs the sample content in the complete player.

#### Scenario: First run
- **WHEN** a developer with the documented prerequisites runs the command on a clean machine
- **THEN** the API answers requests made with the printed API credential and the sample test can be delivered without further setup

#### Scenario: Sample attempt in a browser
- **WHEN** the developer opens the example host page the command prints, answers an item of the sample test, goes through the others, and ends the test
- **THEN** the complete player shows each item, and the kernel holds a result of the completed attempt with the answer

### Requirement: Answers through the loss of a database server
The kernel SHALL acknowledge a change to an attempt only once PostgreSQL reports it committed, with `synchronous_commit` as the server sets it, so that where each commit waits for one of two standbys, an acknowledged change is held by the standby that `docs/operating.md` has an operator promote. Every instance of each service SHALL serve again once that standby answers at the primary's address, without being started again.

#### Scenario: Primary lost during an examination
- **WHEN** each commit waits for one of two standbys, the primary is lost while candidates answer, and the standby that holds more is promoted and given the primary's address
- **THEN** no answer acknowledged before is missing, and the services take the candidates' next answers

#### Scenario: Last standby lost during an examination
- **WHEN** commits wait for a standby, the last one is lost while candidates answer, and `synchronous_standby_names` is emptied in the configuration file and read again
- **THEN** the kernel takes the candidates' next answers

### Requirement: Attempts kept
The kernel SHALL keep an attempt, with its responses, its activity trail, and its result, until its candidate is erased or its delivery deleted, whatever its age.

#### Scenario: Attempt of ten years ago
- **WHEN** an attempt was completed 10 years ago, and the kernel deletes what has expired
- **THEN** its activity trail and its result, with the responses, are returned as before

### Requirement: Restored backup
An installation restored from a backup of its databases and, made after it, a copy of its object store SHALL serve every tenant, its content, and its attempts as they were when the databases were backed up, on another database server too. The events the databases hold SHALL keep their positions, and every event recorded after the restoration SHALL follow them, so that a client goes on reading the event log from the position it stored.

#### Scenario: Backup restored on another server
- **WHEN** an installation with a completed attempt and an open one is backed up, and restored on a database server that has run fewer transactions
- **THEN** the result of the completed attempt and the events are those retrieved before, the candidate of the open attempt sees the item with its image and ends the attempt, and a client that reads after the last event it read before receives the events of that end
