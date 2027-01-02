# Kernel

How the kernel works, the binary `provatia-kernel`, for whoever builds on it or changes it: what it stores where, what it does by itself, and what bounds it. [Installing](installing.md) and [Operating](operating.md) say how it is run, the [API guide](kernel-api/README.md) covers its HTTP API, and `specs/kernel/` states what it must do.

```mermaid
flowchart LR
  clients["Clients and candidates' browsers"] --> instances["Kernel instances, each serving any request"]
  instances --> database[("PostgreSQL: everything but files")]
  instances --> store[("Object store: assets and candidate files")]
  instances --> engines["CAT engines"]
  instances --> collector["OpenTelemetry collector"]
```

An instance keeps no state of an attempt: whatever it caches it can read again.

## Tenants

An API credential and a candidate session token begin with the tenant's identifier, so a request names its tenant to the database before it reads anything there. The statement that finds the secret reads the tenant's state too.

Three layers keep tenants apart, and each has tests that fail without it:

| Layer | Keeps apart |
|---|---|
| The credential | A request acts for the tenant that its API credential or candidate session token belongs to, and can name no other |
| The policies | Row-level security, forced on every table that names a tenant, shows a transaction only the rows of the tenant it acts for, so a query without a condition on the tenant answers `not_found` for another's |
| The roles | A transaction takes a role that may do only its work, as `provatia_tenant` for a tenant's data, and `provatia_directory` for what goes on across tenants, which reads their names and states alone |

A tenant has one client that starts attempts, since whoever holds a second API credential with `attempts:write` starts attempts in every delivery of the tenant, those of the other client included. While one is neither revoked nor expired, `credential issue` refuses another and names the first: create a tenant for the new client. To replace the credential of the client there is, issue the second with `--even-if-another-starts-attempts`, and revoke the first once the client has it.

### What a tenant uses

`provatia-kernel tenant usage --tenant <tenant> --month 2026-11` prints what a tenant used in a month in UTC, by which to bill it:

```json
{ "month": "2026-11", "attempts_started": 1204, "stored_bytes": 734003200 }
```

| Member | Counts |
|---|---|
| `attempts_started` | The attempts that started in the month, previews left out. One whose candidate was erased or whose delivery was deleted since still counts |
| `stored_bytes` | The bytes of the content and the candidate files stored now, whatever the month. An asset in several packages counts once. Responses, activity trails, results, and what the database adds to a row are left out |

- Read each month soon after it ends, and keep the answer. It can be read until its first day lies 89 days back, as `2026-11` until the end of 29 January 2027, since the events it is counted by are [kept for 90 days](kernel-api/events.md#how-long-events-are-kept).
- To bill by the bytes of a whole month, read them each day.

### Suspending a tenant

`provatia-kernel tenant suspend --tenant <tenant>` suspends a tenant, and `tenant reinstate` ends the suspension. Its data is kept meanwhile, and a request with a valid API credential, candidate session token, or asset URL of it is answered with `403` and `tenant_suspended`. Every instance refuses the requests it receives once the command has ended; one received before, such as a read that waits for an event, is answered. The suspension stops no time and no work asked for before: an attempt whose time ends is completed, a delivery closes at its `ends_at`, and an erasure is carried out.

### Deleting a tenant

`provatia-kernel tenant delete --tenant <tenant>` deletes a tenant for good. While a delivery of it is open or an attempt not completed, it refuses, with exit status 2 and how many there are; `--even-if-open` deletes those too.

```mermaid
flowchart LR
  mark["Mark the tenant as deleting, from when on its requests are refused"] --> rows["Delete its rows: 10 attempts or deliveries, or 100 rows, a transaction"]
  rows --> objects["Remove its objects"]
  objects --> record["Replace its own row by its identifier"]
```

- Read [what the tenant used](#what-a-tenant-uses) first, where you bill by it: the deletion takes the events and files it is counted by.
- An interrupted deletion leaves the tenant listed as `deleting`; the same command goes on with it. A tenant already deleted is left as it is, with exit status 0.
- A request that outlasts the deletion may still write an object. The [collection](#collection) removes it, knowing the tenant's identifier as a deleted one's.
- Calls to CAT engines not yet sent are dropped, so an engine is not told that the sections of an open delivery ended. Close the deliveries first, and wait until their attempts are completed.
- A backup taken before holds the tenant still, and one restored brings it back: delete the tenant again.
- A tenant of 5,000 attempts with 200 entries in the trail of each took 14 seconds.

## Object store

The object store holds what is too large for a row. An object is written before the transaction that names it, and in a store that is a directory it is on the disk by then, so that a loss of power takes none that a row names. Its key is one that no other write uses, and it never changes:

| Object | Key |
|---|---|
| An asset's bytes, once for all assets of the tenant that share them | `tenants/<tenant>/objects/<SHA-256 digest>/<object>` |
| An upload, until its digest is known | `tenants/<tenant>/uploads/<upload>` |
| A candidate file | `tenants/<tenant>/attempts/<attempt>/files/<file>` |
| An empty one that the first instance stores, by which every later one [knows the store](operating.md#health) | `installations/<installation>` |

### Collection

A request that fails after it wrote an object leaves one that no row names, and content once deleted leaves its root, with assets that nothing presents. Once a day, one instance removes both:

```mermaid
flowchart LR
  lease["Take the lease object_store_collection, 24 hours after the last collection ended"] --> roots["Delete each tenant's roots that store no content and were added to more than 30 days ago"]
  roots --> list["List its objects last written more than an hour ago"]
  list --> check["Look for the row that names each, 1,000 at a time"]
  check --> remove["Remove those that none names, and every upload left"]
```

No object still needed is removed, since a request commits the row that names an object within 15 minutes of starting to write it, or 32 for a candidate file, or is refused with `temporarily_unavailable`. A tenant whose objects cannot be collected is logged as `the objects of a tenant were not collected`, and the next collection tries again.

## Capacity

What a candidate takes of the processors, in milliseconds, with tests of 100 questions on the processors of servers (AMD EPYC 7763, 9V45, and 9V74, and for the minute at work Intel Xeon 8573C and 6975P-C too):

| A candidate who | Kernel | Its PostgreSQL | Assessment platform | Its PostgreSQL |
|---|---|---|---|---|
| Enters with an access code, and waits | 0 | 0 | 1.3 to 2.0 | 2.8 to 4.4 |
| Starts, and gets the first question | 4.0 to 4.4 | 8.0 to 8.6 | 1.8 to 2.0 | 3.9 to 4.0 |
| Works for a minute: saves an answer, moves on, and waits for changes | 2.4 to 6.8 | 3.3 to 7.6 | 0 | 0 |
| Comes back after a power cut | 2.7 to 3.2 | 4.2 to 5.3 | 2.7 to 3.3 | 4.6 to 5.3 |
| Ends, with 1 answer, and with 100 | 6.3, 7.4 | 7.0, 7.3 | 1.1 with 1 | 0.9 with 1 |

The least of a minute at work was measured on the fastest of these processors, with nothing else at work on the machine, and the most on the slowest, four of which all services shared with other work. The other rows were measured with nothing else at work: on a machine that is shared, count half as much again.

Multiply by the candidates, and divide by the milliseconds in which they come: 10,000 who start within a minute take 0.7 CPUs of the kernel and 1.4 of its PostgreSQL, and at work up to 1.1 and 1.3. Give twice what this comes to, since a candidate waits longer once a processor is busy. An instance limited to 0.5 CPUs that shared the slowest processors took 0.37 with 5,000 candidates at work, and answered 99 of 100 saves within 16 ms; with 6,000 it took 0.44, and answered them within 83 ms; and 7,000 were more than it serves. On the fastest, 7,000 took 0.34, and it answered within 11 ms.

Whatever the processors, an instance has room for 10,000 candidates who wait, and ends attempts one after another, some 25 to 30 a second.

The memory of an instance adds up from its bounds:

| For | Memory |
|---|---|
| The process, serving the budgeted rates | 64 MiB |
| Its [caches](#caches) | 144 MiB |
| The tests and stimuli it reads for attempts, each until it is built | 128 MiB |
| Candidates who wait for a change | 66 kB each, 16 KiB of it the HTTP library's two buffers: 630 MiB for 10,000 |
| The files that candidates hand in, and assets sent alone, as they [arrive](#limits) | 256 MiB |
| **An instance of an examination** | **1,222 MiB** |
| Packages it receives, imports, and exports | 256 MiB |
| The documents of the one package it works on | With that package, 256 MiB |
| The assets of that package, sent to the object store as they are expanded | 64 MiB |
| QTI documents and stylesheets sent alone, and the documents it describes | 272 MiB: 16 for the documents sent that wait for their turn, and 256 for the one being read, with the documents it refers to |
| The files of the [adaptive sections](#limits) it creates on their CAT engines, and the requests that send them | 150 MiB, measured with 48 MiB of files |
| **An instance that also takes content and creates deliveries** | **2,220 MiB** |

Give the kernel's container 2,278 MiB, as `installation/compose.yaml` does. An instance that only delivers needs the 1,222 MiB.

Beside these, ending an attempt takes up to 32 MiB when its responses are as long as they [may be](#limits), about half a million words; files are not among them. While every bound above is reached, the 58 MiB left of 2,278 hold one such end. Beside the 907 MiB that the process was measured to take at most, below, they hold 42 at once.

Reading a stored test takes at most what is [counted](#the-memory-of-a-packages-documents) for its documents: 16 MiB for 100 items of 6 kB of prose, of which it took 6, and 125 MiB for one near the most that a test [may take](#limits), of which it took 101. Those asked for at the same moment share the 128 MiB above, and one that finds no room [waits](#limits): candidates who start several tests near that limit at once are let in one test after the other, and keep no connection from anybody else meanwhile. Describing a test holds one of its items at a time.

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

The process gives most of what it freed back to Linux. While all were at work, a candidate's state was read within 185 ms at most. The bound of the 10,000 that wait is half as much again as they were measured to take: in the reference environment of [`performance/`](../performance/README.md) the process held at most 442 MiB from its start until they had arrived and waited ([baseline](../performance/baseline.md)).

## Growth

No request of a candidate reads more as its delivery, its tenant, or the installation grows, but for a row of each rescoring of the delivery that its attempt reflects, and none sends more statements in a longer test. The tests of `growth.rs`, `content_growth.rs`, `tenant_growth.rs`, `tenant_usage.rs`, and `work_growth.rs` in `crates/provatia-kernel/tests/kernel/` count both. With `n` the items of the test:

| Request | Rows of the database | Memory and CPU |
|---|---|---|
| Save, play, upload | Those of the item, and for an item the candidate is not at also those of the item they are at and the plan | The item, or 5 MiB of the upload |
| Retrieve, move, submit | Those of the items left and reached, and the plan, one row that names each item in 50 bytes; `n` in a test that reads its outcomes before it ends, such as one with a pre-condition | The same |
| Start | Those of the attempt, its plan among them in one | `n` |
| Complete, review | `n` | `n` |
| Scores of a result | `n`, and the revisions the result has; written are the items scored, and a revision with what the scores changed | The content of the test, and the result, which is the answer |
| A result, or a list of results with their items | Those of the page, and of each result every revision up to the one asked for, since each holds only what it changed: 40 essays marked one by one are stored once, and the marks once each | The page, up to 8 MiB |
| Waiting request | None while it waits | Constant |
| Content list, topics | The page, through an index of the order, the kind, the topic, and the identifiers named; with `title`, `interactions`, or `interactions_except`, those of the kind and the topic in order until the page is full, 1,900 pages for a title that only one of 100,000 holds | The page |
| Delivery list | The page, through an index of the order, the state, or the test, and each rescoring of its deliveries; with `title`, those of the state or the test in order until the page is full, every open one for a title that none has, as when an instructor looks for one in the [picker](lti-tool.md#resource-links) of the LTI tool; with `state=closed`, while an end that has passed waits to be applied, the open ones that come first too, 3,001 rows for a page of one behind 3,000 of them | The page |
| What refers to a content object | The test versions that pin it, those before the latest included, and the items and sections that refer to it | The page |
| Deliveries of an item or a stimulus | The test versions that pin it, and the deliveries of each; of a stimulus, the deliveries of the tests that pin it, and the rescorings of each | The page |
| Description of a test | `n`, their documents 8 MiB at a time, as they are once read | What is described of each item, its section documents, and those 8 MiB |
| Deletion of content that is referenced, which is refused | Those of the deliveries and test versions that reference it, which `detail` counts | The same |
| Import, export | The rows of the package's files; for an export, also the manifest of each import they came from, 8 MiB at a time | The archive, and the files read or stored at once; for an export, also one of those manifests |
| What was corrected since a delivery | `n`, the latest version of each item, of its stimuli, of each section, and of the test, every version of those on the page, and the stimuli that the test versions of its rescorings pin | The documents of the test, and of the items on the page in each version that a candidate was given |
| Whom annulling an item reaches | The attempts of the delivery, each with its plan: 0.3 s for 10,000 attempts of 100 items, and up to 1.4 beside 30,000 of other deliveries | The content of the test |
| Rescoring, its request | The completed attempts of the delivery, counted in one index | The content of the test |
| Rescoring, erasure, and deletion of a delivery, in the background | Those of the attempts, 10 at a time | Constant, or the content of the test |
| The count of attempts in progress, every 5 seconds | Those not completed, through an index of them alone | Constant |
| The record of an [outage](#outages) | The deliveries of every tenant, once: 16 ms for 100,000 of them | The tenants, and the deliveries whose end moves |
| Events of some types | Those after the position until the page is full, at most 10,000: an index of the types would spare them, and each event recorded would pay for it | The page |
| Event lag, every 5 seconds | The positions the credentials of each tenant read, and one event of each tenant: the one work of an idle installation that grows with its tenants, since the gauge says which of them is not read | The tenants whose log is read |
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

The trigger `hold_sequence` takes the number held, one for each transaction, as an advisory lock that no other transaction waits for, and the function `provatia_event_horizon` looks for the lowest in `pg_locks`. A transaction that records no event holds none back, whatever else it does on the server. When events stop arriving, this query, run in the tenant's database, names the transaction that holds them:

```sql
SELECT pid, xact_start, state, query FROM pg_locks JOIN pg_stat_activity USING (pid)
WHERE locktype = 'advisory' AND objsubid = 2 AND datname = current_database()
  AND database = datid ORDER BY classid, objid LIMIT 1;
```

### Event positions

A position is the event's number in the sequence of its database, encrypted under a key of the tenant's, so that it counts no other tenant's events. The key is never rotated, since clients store positions. A leaked key reveals those counts alone.

## Background work

Every instance runs each worker, and the three kinds that run once for the installation hold a lease:

| Work | Listed in | Runs |
|---|---|---|
| Time limits, the openings and closes of scheduled test parts, and the ends of deliveries | `attempt_deadlines`, `delivery_ends` | When each is due |
| Erasures, deletions of deliveries, and rescorings | `bulk_jobs` | Once asked for |
| Calls to CAT engines | `cat_engine_calls` | Once queued, 64 at once |
| The note that the instance [serves](#outages) | `serving` | Every 5 seconds |
| When it last [heard](#candidates-cut-off) each candidate | Its memory, and then `heard_attempts` | Every 20 seconds, 1,000 a transaction |
| [Collection](#collection) of the object store | `leases` | Every day |
| Deletion of expired idempotency keys, candidate session tokens, and [events](kernel-api/events.md#how-long-events-are-kept), 1,000 a transaction | `leases` | 30 minutes after the last deletion ended |
| [Gauges](operating.md#logs-and-telemetry), by instances that export | `leases` | Every 5 seconds |

### What is kept

| Data | Until |
|---|---|
| An attempt, with its responses, its activity trail, and its result | Its candidate is erased, or its delivery deleted |
| An event | 90 days after it was recorded, within 2 hours |
| An idempotency key; a candidate session token | 24 hours after its first use; its expiry; within 1 hour each |
| Content: each version, and the root that holds it with its assets | The content object is deleted; the root and its assets 30 days after the last asset was added, within a day |
| All of a tenant's | The [tenant is deleted](#deleting-a-tenant) |

A client that reads after a position whose next events are deleted is [told so](kernel-api/events.md#how-long-events-are-kept).

Versions replaced by later ones stay, since each can be read, delivered, and exported, and so does each revision of a result. What a year of them takes, from the size of a row with its indexes:

| Each | Takes | At this rate | In a year |
|---|---|---|---|
| Version of a document | The document | 100 a day of 20 kB | 0.7 GB |
| Asset imported again unchanged | 0.8 kB, since its bytes are stored once | 1,000 a day | 0.3 GB |
| Asset imported changed | Its bytes | 20 MB of recordings a day | 7 GB |
| Result of 50 questions, 10 of them essays of 2,000 characters | 13 kB, nearly all of it the essays | 100 a day | 0.5 GB |
| Mark of one essay, in a request of its own | 0.6 kB, however many essays the test has | 1,000 a day | 0.2 GB |

### Queues

```mermaid
flowchart LR
  claim["Claim the row due longest, for 60 s"] --> process["Process it, in transactions of its tenant"]
  process -- succeeded --> done["Delete it, or store when it is due next"]
  process -- failed --> wait["Claim it again after 1 s, then 2, up to 4 minutes"]
  process -- "the instance is lost" --> ends["Claimed by another instance once the 60 s end"]
  wait --> claim
  ends --> claim
```

- A row may be processed twice, so every step changes nothing when it is repeated.
- A row that fails is logged as the warning `a queued row was not processed`, with the queue, the tenant, the attempt or the delivery it concerns, its `failures` in a row, and the causes, and is counted by `provatia.queue.failures`. It is tried until it succeeds, beside the rows that have not failed, and holds up none of them: end the cause, and the work follows within 4 minutes.
- A claim that fails is counted with them, and logged as the warning `a queue's rows were not claimed`: no row of the queue is processed until one succeeds.
- A database server that is gone without closing its connections holds a worker up for [50 seconds](#limits), after which it claims and processes on a new one.

### Deadlines

A request about one attempt or one delivery applies a time limit or a delivery's end that has passed before it does anything else, so none finds the attempt in progress after it. The worker applies it for a candidate who sends nothing, at most a second late and the time processing takes: some 25 to 30 attempts of 100 questions a second on an instance ([Capacity](#capacity)), so that two instances take about a minute for 3,000 whose time ends at once. Until then, a list of deliveries shows the delivery closed, one of attempts shows the attempt as it was, and a start returns it. A list that completed them itself would keep its reader waiting 3 to 4 seconds for a page of 100. A waiting request applies one itself that is 5 seconds late, one request at a time on an instance, so that a candidate learns of it whatever became of the worker.

### Outages

While no instance serves, candidates go on writing and nobody can give them time, so their time stands still. Every instance notes every 5 seconds in the database that it serves, once PostgreSQL has written a file of 700 kB there and removed it: on a full disk, which refuses what candidates save, the note alone would still find room. The first note after more than 15 seconds without one, by the database's clock, records an outage, from the note before it to itself, and so does the first after that clock was [set forward](installing.md#clocks) by more than 10:

| What | Through an outage |
|---|---|
| A request, or a deadline, that comes before the outage is recorded, up to 5 seconds after an instance serves again | The request is refused with `temporarily_unavailable`, and the deadline waits: nothing is decided by a time that counts the outage |
| An attempt in progress | Stands still from the beginning of the outage to its end, as if suspended. It does so once a request or a deadline next comes to it, since a statement over 10,000 attempts would keep them all waiting |
| An attempt on a break, or one that awaits the opening of a test part | Leaves both at their hour. Where that has passed, its time runs from the end of the outage on |
| The end of a delivery with an open attempt that falls within the outage, or less than 24 hours after it | Moves by as long as the outage lasted. Every other stays, for a client to move |
| A scheduled test part, for whoever starts after the outage | Closes later by as long as the outage lasted in it, as for those who were in it |
| The time for which a call to a [CAT engine](#cat-engines) may fail | Leaves the outage out |

A restart within 15 seconds of the last note is none, and its time is the candidates' loss. Where an instance starts so again and again, each start less than 5 minutes after the last, every one but the first ends an outage from 6 seconds on: an instance that serves leaves no longer between two notes, though one of them failed. So a restart beside another instance is none, and a kernel that crashes in a row costs the candidates the first crash, and those that last less than 6 seconds.

Of an outage tell the trail of each attempt that stood still, the event `outage.ended` of every tenant ([Events](kernel-api/events.md#event-types)), and the kernel's log, by a warning with when it began, when it ended, and how many attempts were in progress. A backup holds the last note before it, so the first after its restoration records the time between.

### Candidates cut off

A page that is connected sends a request at least once a minute, since its waiting request takes 55 seconds. One that a busy instance refuses it sends again after the 30 to 60 that `Retry-After` asks for and up to 30 of its own, so whoever is refused counts as heard until 30 seconds later. A candidate of whom nothing was heard for more than 90, though their attempt is in progress, is cut off: the page is closed, the computer dead, or the network gone. `GET /v1/attempts/{attempt}` and the list of a delivery's attempts give since when, in `last_heard_at`, for as long as it lasts, and of an attempt that a client suspended too, whose page goes on asking, but of none on a break. The attempt's activity trail keeps it once it is over: with the `reconnected` entry of the candidate heard again, or with the suspension or the completion that came first.

It counts from the start or the last resumption where nothing was heard since, and from the end of an [outage](#outages) that met them connected. `heard_attempts` is unlogged: a database server that crashes, or a replica that takes its place, begins with it empty, and tells of no attempt until its candidate has sent another request.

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
  A->>Q: queue the call, as the section is entered, a stage is exhausted, or the section is left with answers not reported
  W->>Q: claim the call
  W->>E: Create Session, or Submit Results
  E-->>W: the next stage, or the last outcomes
  W->>A: add the stage's items, or revise the result, and end the call
```

| When | The kernel |
|---|---|
| A call fails, or answers what the section cannot take | Logs a `warning`, and sends it again after 1 second, then twice the last wait, up to 30 seconds; the attempt waits, and its time stands still but for that of a scheduled test part |
| It still fails 10 minutes after the first failure | Ends the section with the items presented, reports it in the result, and goes on with the test |
| A [last report](kernel-api/adaptive-tests.md#the-last-report) fails | Sends it again with waits of up to 15 minutes for 7 days, or until the engine has refused it for 10 minutes, with 400 or 404 and no other failure between; then gives it up, and logs an `error` naming [the attempt](operating.md#logs-and-telemetry) |
| An engine does not answer | Holds at most 8 calls to it, so that no call to another engine waits |
| More than 8 calls to an engine wait, as when a room ends at once | Sends those that a candidate waits for before last reports and ending calls |
| An ending call fails for 10 minutes | Sends it no more, and logs an `error` naming [what the engine still holds](operating.md#logs-and-telemetry); nothing else changes |
| The credentials of a stage's call do not open, since their key [is lost](operating.md#losing-a-key) | Logs the queue's failure; the attempt waits until they are [given anew](kernel-api/adaptive-tests.md#credentials-given-anew). A last report is sent for 7 days, and an ending call for 10 minutes, as one that the engine does not answer |

The outcome variables an engine returns join those of the test and of the items its section has presented, and the attempt's result holds them, declared or not. One declared and reported without a value, with a number that is not finite, or with one outside its range awaits a score, while the test's rules read it as reported. The test and an item declare one they read `externalMachine`, by the identifier the engine gives it: `variable-identifier-ref` maps no name. What the kernel reports to an engine is the results of the items the section has presented, the minimum of the CAT 1.0 implementation guide, section 4.3.1, and not the results of the whole test that the guide recommends beside it.

The kernel calls an engine only over `https` and at public addresses, checked again as each connection is made, and follows no redirect and no proxy. `PROVATIA_ALLOW_INSECURE_CAT_ENGINES` lifts the first two, which a warning at the start says.

## Caches

Content never changes, so a cached version is never stale:

| Cache | Holds at most |
|---|---|
| Test versions, each with its items as candidates see them | 128 MiB, at the most that they take, 1,250 bytes for each element, 1,750 more for each WAI-ARIA attribute, and 3 for each byte of XML: about 40 tests of 100 items of 1.5 kB. A larger test is kept in the place of the others, and tests share the items they have in common |
| Stimuli | 16 MiB, counted alike |
| Tenants' asset keys | 4,096 |

## Limits

A request takes one of the [connections](installing.md#databases) of its instance for its transactions alone, so their number bounds the requests served at once.

| Time | At most | Then |
|---|---|---|
| Waiting for a connection, or for a lock | 10 seconds each; for the first connection of a request a quarter of a second, once others have waited for one at every moment of the last 10 seconds, so that an instance asked for more than it serves answers the rest soon | `temporarily_unavailable`, with `Retry-After: 1`, and for a candidate, once others have so waited, with 30 to 60, since thousands who came again after a second would leave no time to serve anybody; the request can be repeated |
| Waiting for room for a package, a document, or an asset, or for its turn, and for room for a test or a stimulus to be read | 10 seconds each | `temporarily_unavailable`, with `Retry-After: 10` |
| Waiting for room for a candidate file | 25 seconds, within the 30 that the player waits beyond the time of its file | The same |
| A statement | 30 seconds | The same |
| A request, or work in the background, that holds a connection and hears nothing, the database server gone without closing it | 50 seconds, more than a lock and a statement may take | The request is answered `temporarily_unavailable`; the work fails, and is tried again |
| Recording what a candidate did at an item before a client suspended the attempt | 90 seconds from the suspension: the 65 within which the player learns of it, 55 that its waiting request asks for and 10 until it gives up one whose answer was lost, and the 21 that a recording of 7 minutes takes at 750 kbit/s | `attempt_suspended`; the player holds it, and sends it once the attempt resumes |
| Receiving a request's head, the wait of an idle connection included | 30 seconds | The connection is closed; a proxy in front keeps its idle connections for less |
| Receiving nothing of a body, and receiving a JSON body or a QTI document | 1 minute | `request_timeout`; the request can be repeated |
| Receiving a package or an asset | 10 minutes | `body_too_slow` |
| Receiving a candidate file | 27 minutes, in which 20 MB arrive at 100 kbit/s | `body_too_slow` |
| Sending an export | 10 minutes | The connection is closed before the length the response states |
| A request to the object store | 10 seconds until a read, a listing, a removal, or the beginning of an upload is answered; 2 minutes to store an asset or 5 MiB of one, to copy one, or to read one whole; 10 minutes for 5 MiB of a candidate's file, and for an asset that a browser receives | `temporarily_unavailable`, with `Retry-After: 1`, and the cause in the log |
| A call to a CAT engine or its token endpoint | 10 seconds to look its host up, 10 seconds to connect, 30 seconds for the answer | [CAT engines](#cat-engines) |
| An export of telemetry | 10 seconds | It is tried again |

| Size | At most |
|---|---|
| A package | 128 MiB; its files uncompressed, 100 MB each, a stylesheet or a QTI document 2 MiB, and 500 MB together |
| An export | 1,000 item versions; its files uncompressed, 128 MiB together, and its package, 128 MiB |
| Packages an instance works on at once | 1; a further request waits, and an instance holds at most 256 MiB of packages, those it receives and the exports it sends included. An import goes on when its client leaves, and a repeat with the same idempotency key is answered with what it stored |
| The documents of a package, read | 256 MiB of memory less the length of the package, or of the files of an export ([below](#the-memory-of-a-packages-documents)) |
| A QTI document | 100,000 elements and attributes; the largest of the conformance fixtures has 4,602. 1,000 references to assets and stimuli, each image of a `srcset` counted. 2 MiB |
| QTI documents, sent alone or described, and stylesheets sent alone, that an instance reads at once | 1; a further request waits its turn, and the instance holds at most 16 MiB of those received |
| The rules that the response processing templates of a package write into its items | 500 MB together |
| The documents a test sent alone refers to, read | 128 MiB of memory, counted as those of a package are |
| Tests and stimuli of attempts that an instance reads at once | 128 MiB of memory, counted as the documents of a package are; one that takes more, as a test with its corrections may, is read alone |
| What the tests of one request lead to | 100,000 items, section documents, and stimuli, each counted for every reference and path that leads to it |
| An item, with its stimuli at each reference to them | 8 MiB of text, all of which a candidate who opens it is sent |
| A candidate file | 20 MB |
| Candidate files and assets that an instance receives at once | 256 MiB, of each at most 5, however slowly it is sent: 51 whose length is more or unknown, or more that are shorter. A further one waits. Slow senders take none of it behind a proxy that [takes a body whole](installing.md#in-front-of-the-services) before it passes it on |
| The responses of an attempt together, in JSON | 4 MiB, each value of a list or a record counted as 150 bytes more; what ending it takes is under [Capacity](#capacity) |
| A page of results | 8 MiB, or one result of more |
| An asset | 100 MB; a stylesheet, 2 MiB, and 1,000 files that one sent alone names |
| Items placed when a root is created, and sections | 1,000 of each |
| A file of an adaptive section | 16 MiB |
| The files of adaptive sections that an instance sends CAT engines at once | 48 MiB, those of one section at least; a further section waits, and after 10 seconds its delivery is refused with 503 and `Retry-After` |
| The module resolution files that an item created through the API names, together | 1 MiB |
| A path in a package or a root | 1,024 bytes |
| What a QTI document nests, declares, names, and holds, and its patterns | `specs/qti/content-model` "Reader limits", "Length of a name", "Size of a document", "Assets of a document", "Length of an identifier or a title", "Depth of sections across documents", and "Bounds of a regular expression" |
| Other bodies, their nesting, and the errors listed | [API conventions](kernel-api/conventions.md) |

### The memory of a package's documents

Reading a document takes up to 150 times the memory of its text, and a ZIP archive may hold that text in a thousandth of its length. The kernel therefore counts what a document will take before it reads it:

| Part of a document | Counted |
|---|---|
| An element | 1,300 bytes while it is read; 500 in the manifest |
| An attribute | 250 bytes while it is read, and 1,000 more for a `role` or an `aria-` one; 450 in the manifest |
| The text, markup included | 6 bytes for each of its bytes while it is read, and 100 more for each space |
| A test or a section document, which is held until the package is stored | Two thirds of what reading it took |
| An item or a stimulus, of which the kernel holds its references and variables | 2,000 bytes, and 300 for each variable, with its name |
| A reference to a file or to another document | 600 bytes, with the reference and the path it names |

Of 47,000 documents and manifests measured in a release build, each repeating one construct, none took more than 93 % of what is counted for it.

A package of a test and 5,000 items of the `qti-examples` corpus, 109 elements and attributes each in the mean, takes:

| The manifest, and the test | Counted for 5,000 items | Items one package may hold |
|---|---|---|
| Without metadata, references with an `identifier` and an `href` | 38 MB | 32,500 |
| Without metadata, references with a category and a weight | 53 MB | 25,500, in two tests |
| With LOM and QTI metadata for each item, and those references | 192 MB | 6,500 |
| The same metadata without line breaks and indentation | 145 MB | 9,000 |

One test refers to at most 14,000 items with a category and a weight, or 33,000 without, since a document holds at most 100,000 elements and attributes. The largest package of that corpus that validates holds 55 files, and counts 0.8 MB.

An export counts in the same way. It reads the manifests of the imports that its content came from one after the other, and keeps of each the resources of the files it holds, so that a test whose items come from many large banks takes no more than one from a few. Of seven exports at the limits, one of 120 MB of files and 24 MB of metadata took the most, 440 MiB of the 512 that a package and its documents are given [above](#capacity).
