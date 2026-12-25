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
The kernel SHALL write each object under a key of its own, and commit the row that names it within 15 minutes of starting to write it, or commit nothing and refuse with 503 and `temporarily_unavailable`. The first collection to begin 45 minutes or more after an object's last write SHALL remove it when no stored row names it, and never one a request writes meanwhile; the 30 minutes past the 15, chosen, cover a late commit and clock skew.

#### Scenario: Import whose commit failed
- **WHEN** an import stores the bytes of a new asset and its transaction fails to commit
- **THEN** a collection that begins within 45 minutes of the write leaves the object, one that begins later removes it, and the objects of stored assets stay

#### Scenario: Same bytes stored again during collection
- **WHEN** an import stores bytes identical to those of an object that no row names while the kernel removes that object
- **THEN** the import's asset is served with its bytes once the removal has ended

#### Scenario: Abandoned staged upload
- **WHEN** a kernel instance stops after it has staged an asset's body and before it keeps or removes the staged bytes
- **THEN** the first collection that begins 45 minutes or more after they were last written removes the staged bytes

### Requirement: Collection across tenants and instances
A tenant whose objects cannot be collected SHALL NOT keep the objects of other tenants from being removed, and the installation SHALL collect the object store once a day whatever its number of instances.

#### Scenario: Collection past a tenant whose database fails
- **WHEN** the objects of one tenant cannot be collected, as when the directory places it on a database that is not configured, and another tenant holds an object no row names, last written 45 minutes ago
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
A queued row of background work, a deadline, a bulk job, or a call to a CAT engine, whose processing fails for a cause of the kernel's, such as a database that does not answer, SHALL be processed again 1 second after its first failure in a row, then after twice the previous wait, up to 16 seconds, and each failure SHALL be logged with the number of failures in a row. A CAT engine's failure to answer a call is retried as "Engine failures" in `specs/kernel/adaptive-delivery` states.

#### Scenario: Deadline whose processing keeps failing
- **WHEN** the processing of an attempt's deadline has failed three times in a row
- **THEN** the deadline is claimed again 4 seconds after the third failure

### Requirement: Database server lost without closing
A database server that is gone without closing its connections SHALL hold up the deadlines and the ends of deliveries for at most 1 minute once another answers in its place.

#### Scenario: Deadline after the database server was replaced
- **WHEN** the connection on which an instance applies a deadline is lost without being closed, and the database answers on new connections
- **THEN** the instance applies the deadline within 1 minute

### Requirement: Unfinished uploads
The parts of an upload that was never completed, as when the instance receiving it stopped, SHALL be removed: by the first collection that begins 45 minutes or more after their last write, in a filesystem object store, and by the bucket's lifecycle rule, which an installation configures to abort a multipart upload not completed within 1 day, in an S3-compatible one.

#### Scenario: Upload part left in a directory
- **WHEN** a kernel instance stops while it receives an asset's body into a filesystem object store, leaving a part of the upload
- **THEN** the first collection that begins 45 minutes or more after it was last written removes the part

### Requirement: Stateless instances
Any number of kernel instances SHALL run against the same databases and object store, each able to serve any request. With a filesystem object store, every instance SHALL use the same directory.

#### Scenario: Attempt served by two instances
- **WHEN** consecutive requests of one attempt are served by different instances
- **THEN** the attempt behaves exactly as if one instance had served them all

### Requirement: Tenant distribution
The kernel SHALL run with one or several databases, each tenant's data wholly within one, with no operation that reads or writes tenant data in more than one database. Background work SHALL cover every configured database.

#### Scenario: Two databases
- **WHEN** two tenants are placed on different databases and both run a delivery
- **THEN** every statement that reads or writes a tenant's data is sent to that tenant's database only

#### Scenario: Deadline on the second database
- **WHEN** an attempt of a tenant on the database `eu_2` reaches its maximum time while its candidate is idle
- **THEN** the attempt is completed, as one on the database `main` would be

### Requirement: Schema of another release
The kernel SHALL refuse to start when any configured database has a schema older than its own, or newer and not declared compatible with it.

#### Scenario: Schema too old
- **WHEN** the kernel is started against a database whose schema is older than its own
- **THEN** it exits with a message stating its own schema version and the database's, and applies no migration

#### Scenario: Schema newer and not compatible
- **WHEN** the kernel is started against a database migrated by a later release whose migrations do not declare the kernel's schema version compatible
- **THEN** it exits with a message stating its own schema version and the database's

### Requirement: Upgrades without interrupting attempts
Instances of two consecutive releases SHALL serve the same attempts interchangeably against the newer release's schema, so that an installation is upgraded by migrating the database and replacing instances one at a time while attempts are open. An attempt opened before an upgrade SHALL continue with the content, order, and values the candidate was already shown.

#### Scenario: Rolling upgrade during an examination
- **WHEN** the database is migrated and instances are replaced one by one while attempts are open
- **THEN** no candidate request fails, no response is lost, and no candidate's presented items change

#### Scenario: Installation by Compose upgraded during an examination
- **WHEN** an installation published by its proxy on one host is upgraded with the commands of `docs/operating.md` while 20 candidates answer
- **THEN** no request of a candidate to the kernel fails, and each attempt ends with the answer acknowledged last

#### Scenario: New kernel that does not become ready
- **WHEN** the new kernel of that upgrade ends as soon as it starts
- **THEN** the commands stop before the earlier kernel is stopped, and the candidates go on answering

### Requirement: Readiness of the kernel
Beside its databases, an instance SHALL be ready ("Health reporting" in `specs/services/operations`) only when its object store answers and it has read the suspended tenants within the time `specs/kernel/access` "Suspensions unread" allows.

#### Scenario: Every dependency reachable
- **WHEN** an orchestrator requests `/health/ready` without a credential from a kernel instance configured with two databases, both reachable, and a reachable object store
- **THEN** the endpoint answers 200

#### Scenario: Object store unreachable
- **WHEN** the object store becomes unreachable
- **THEN** `/health/ready` answers 503

#### Scenario: Bucket missing
- **WHEN** the service of the object store answers and has no bucket of the configured name
- **THEN** `/health/ready` answers 503

#### Scenario: Suspended tenants unread
- **WHEN** a kernel instance's reads of the tenant directory fail for 5 seconds
- **THEN** `/health/ready` answers 503

### Requirement: Logs and telemetry contents
Logs, metrics, and traces SHALL NOT contain a request's path, which can hold a signed grant; an API credential's secret or the operator credential; a candidate session token; CAT engine credentials; a candidate identifier; a candidate's responses, comments, or files; a PNP document; or content bodies.

#### Scenario: Authenticated request
- **WHEN** an authenticated request is processed
- **THEN** its log record holds the route it matched and the tenant identifier, and neither its path nor the credential secret

#### Scenario: Trace of a response save
- **WHEN** the trace of a response save is inspected
- **THEN** it identifies the tenant and attempt and contains neither the response value nor the candidate identifier

#### Scenario: Start with a PNP document
- **WHEN** a client starts an attempt with a PNP document that activates `spoken` at initialisation
- **THEN** neither the log records nor the trace of the request contain any part of the PNP document

#### Scenario: Operator request
- **WHEN** a client creates a tenant through the operator API
- **THEN** neither the log record nor the trace of the request contains the operator credential

### Requirement: Operational metrics
The kernel SHALL report request rate, errors, and latency per operation; attempts in progress; overdue attempts, whose elapsed time limit it has not yet applied; pending and failed CAT engine calls; and for each tenant the largest lag of a client following its event log: the events after the last position read by an API credential neither revoked nor expired, counted up to 100,000, a bound on the index entries a count reads.

#### Scenario: Request metrics
- **WHEN** a candidate makes 10 saves and 2 of them are refused
- **THEN** the metrics of the save operation count 10 requests and 2 errors, and its latency histogram holds 10 values

#### Scenario: Attempts in progress
- **WHEN** 1,000 attempts are in progress
- **THEN** the attempts-in-progress metric reports 1,000

#### Scenario: CAT engine calls
- **WHEN** a CAT engine has failed 3 calls for one attempt's stage and the call is still being retried
- **THEN** the metrics report 1 pending CAT engine call and 3 failed ones

#### Scenario: Overdue attempts
- **WHEN** the maximum time of 2 attempts has elapsed and neither is completed
- **THEN** the overdue-attempts metric reports 2

#### Scenario: Event log lag
- **WHEN** a client following the event log, the only one of its tenant, has read up to a position and 5 events are recorded after it
- **THEN** the lag metric reports 5 events for that client's tenant

#### Scenario: Lag of a filtered read
- **WHEN** a client following the event log, the only one of its tenant, reads only events of a type none of the 5 events recorded after its position has
- **THEN** the read answers no event and the position of the last of the 5, and the lag metric reports 0 events for that client's tenant

#### Scenario: Lag of an expired credential
- **WHEN** the only API credential of a tenant that read its event log has expired, and 5 events are recorded after the last position it read
- **THEN** the lag metric reports nothing for that tenant

### Requirement: Operator command line
Every operation of the operator API SHALL also be available as a command of the kernel's executable, run on the host without an operator credential.

#### Scenario: Bootstrapping a tenant
- **WHEN** an operator creates a tenant and issues an API credential for it from the command line
- **THEN** that API credential authenticates requests to the HTTP API for that tenant

#### Scenario: Tenants listed and retrieved from the command line
- **WHEN** an operator lists the tenants of an installation with two databases, and retrieves one, from the command line
- **THEN** each command prints what the operator endpoint answers for the same request

#### Scenario: Tenant suspended from the command line
- **WHEN** an operator suspends a tenant from the command line, and then reinstates it
- **THEN** the command notifies the suspension before it exits, every instance refuses the tenant's requests, and accepts them again once it is reinstated

### Requirement: Local start in one command
The kernel SHALL provide one documented command that starts a complete local installation with a tenant, an API credential, sample content covering every standard interaction, and an example host page that runs the sample content in the complete player.

#### Scenario: First run
- **WHEN** a developer with the documented prerequisites runs the command on a clean machine
- **THEN** the API answers requests made with the printed API credential and the sample test can be delivered without further setup

#### Scenario: Sample attempt in a browser
- **WHEN** the developer opens the example host page the command prints, answers an item of the sample test, goes through the others, and ends the test
- **THEN** the complete player shows each item, and the kernel holds a result of the completed attempt with the answer

### Requirement: Waiting for a tenant's lookup
An instance SHALL look up at most 2 tenants it does not know at a time, and SHALL refuse a request that has waited 10 seconds to look up its own with 503 and `temporarily_unavailable`, so that a directory that does not answer holds no request in a queue without end. It SHALL keep a tenant the directory does not hold as unknown for 60 seconds, so that requests naming it read the directory once.

#### Scenario: Tenants looked up while the directory does not answer
- **WHEN** eight requests at once name tenants an instance does not know, while a lock keeps the directory from being read
- **THEN** each is refused with 503 and `temporarily_unavailable` within 25 seconds

#### Scenario: Unknown tenant named again
- **WHEN** three requests in turn name a tenant the directory does not hold
- **THEN** each is refused as unauthenticated, and the instance reads the directory for that tenant once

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
