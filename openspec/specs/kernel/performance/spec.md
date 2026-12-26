# kernel/performance Specification

## Purpose

Defines the latency and throughput of each candidate operation, and the properties that keep its cost from growing with the size of a test, a delivery, or an installation.

## Requirements

### Requirement: Reference environment
The kernel's performance requirements SHALL be measured on the reference environment:

| Component | Count | CPUs | Memory | Other |
|---|---|---|---|---|
| The environment, load generator included | 1 | 4 of one core type | At least 4 GiB | |
| Kernel instance | 2 | 0.5 each | 640 MiB each | Connected to PostgreSQL directly |
| PostgreSQL | 1 | 1.5 | 1 GiB | Write-ahead log on a 256 MiB in-memory filesystem, which counts towards the 1 GiB |

#### Scenario: Limits of the running environment
- **WHEN** the reference environment is running
- **THEN** the container runtime reports 4 CPUs, each of the 2 kernel instances a limit of 0.5 CPUs and 640 MiB, PostgreSQL 1.5 CPUs and 1 GiB, and PostgreSQL's write-ahead log directory is an in-memory mount of 256 MiB

### Requirement: Kernel performance budget
On the reference environment, each instance SHALL sustain each operation's rate for 5 minutes, with no failed request and with the operation's 99th percentile latency within its budget:

| Operation | Rate per second | 99th percentile latency |
|---|---|---|
| Save response | 500 | 30 ms |
| Retrieve item | 500 | 30 ms |
| Navigate | 250 | 50 ms |
| Submit item in a 100-item test | 125 | 80 ms |
| Start attempt | 75 | 150 ms |
| Complete attempt | 25 | 250 ms |

#### Scenario: Each budgeted operation
- **WHEN** each of the six operations is driven on its own on one instance of the reference environment at its budgeted rate for 5 minutes
- **THEN** its 99th percentile latency is at most its budget and no request fails

### Requirement: Saving a response has constant cost
The pages of the database that saving a response reads to find rows, and the number and stored size of the rows it writes, SHALL NOT grow with the length of the test or with the number of responses already given in the attempt. Half as many pages more, 10 % more bytes, or any difference in the number of rows counts as growth; fewer pages more are those by which the indexes of a larger table are deeper.

#### Scenario: Long test
- **WHEN** a candidate saves a response at the first item and at the 300th item of the same attempt of a 300-item test, after a response to every item between
- **THEN** the second save reads less than half as many pages more than the first and writes as many rows, of less than 10 % more bytes

#### Scenario: Short and long tests
- **WHEN** a candidate saves a response at the first item of a 10-item test and at the first item of a 300-item test
- **THEN** the save in the long test reads less than half as many pages more than the one in the short test and writes as many rows, of less than 10 % more bytes

### Requirement: Cost is independent of delivery size
The pages that a candidate operation reads to find rows, and the rows it writes, SHALL NOT grow with the number of attempts in the delivery, by the measure of "Saving a response has constant cost".

#### Scenario: Large delivery
- **WHEN** each candidate operation is made in a delivery with 500 completed attempts and in the same delivery with 5,000
- **THEN** each reads less than half as many pages more among the 5,000 and writes as many rows, of less than 10 % more bytes

### Requirement: Horizontal scaling
The throughput of candidate operations SHALL grow in proportion to the number of kernel instances while the database uses less than half of its CPU limit: two instances against one database SHALL together sustain twice the save rate of "Kernel performance budget" within its save latency.

#### Scenario: Doubling instances
- **WHEN** saves are driven at the budgeted save rate on one instance, and then at twice that rate spread evenly over two instances against the same database, each for 5 minutes with the database below half of its CPU limit
- **THEN** both runs meet the save budget

### Requirement: Simultaneous start
Each instance SHALL sustain attempts starting at the start rate of "Kernel performance budget" from the first second, with no rise to that rate, for 60 seconds, with no failed start and with the 99th percentile within the budgeted start latency.

#### Scenario: Examination begins
- **WHEN** the load suite starts attempts at 75 per second per instance from the first second for 60 seconds
- **THEN** the 99th percentile start latency is within the budget and no start fails

### Requirement: Waiting requests are answered promptly
On the reference environment, a candidate's waiting request SHALL return within 50 ms of the response to the request that made the change it reports, whichever instance holds it.

#### Scenario: Suspension seen on another instance
- **WHEN** a client suspends an attempt through one instance while the candidate's waiting request is open on the other
- **THEN** the waiting request returns the suspended state within 50 ms of the response to the suspension

#### Scenario: Ending seen on another instance
- **WHEN** a candidate ends an attempt through one instance, as from a second browser tab, while the candidate's waiting request, stating the attempt's current version, is open on the other
- **THEN** the waiting request returns the completed state within 50 ms of the response to the end

### Requirement: Waiting event reads are answered promptly
On the reference environment, while no change that recorded an earlier event is uncommitted, a client's waiting read of the event log SHALL return the event within 1 second of the response to the request that recorded it, whichever instance holds the read.

#### Scenario: Completion seen on another instance
- **WHEN** a client completes an attempt through one instance while another client's waiting read of the event log is open on the other
- **THEN** the read returns the `attempt.completed` event within 1 second of the response to the completion

### Requirement: Events behind an open transaction
On the reference environment, while a change that recorded an earlier event is uncommitted, a client's waiting read of the event log SHALL return the event within 1 second of that change's commit.

#### Scenario: Event behind an open transaction
- **WHEN** a transaction that recorded an event before a client completes an attempt stays open for 5 seconds after the completion, while another client's waiting read of the event log is open
- **THEN** the read returns the `attempt.completed` event within 1 second of that transaction ending

### Requirement: Waiting requests use no database connections
Open waiting requests, of candidates and of clients following the event log, SHALL NOT increase the number of database connections an instance holds.

#### Scenario: Ten thousand waiting candidates
- **WHEN** 10,000 candidates each hold a waiting request open on one instance and nothing changes
- **THEN** the instance holds the same number of database connections as with no waiting request

#### Scenario: A thousand clients following the event log
- **WHEN** 1,000 clients each hold a waiting read of the event log open on one instance and no event is recorded
- **THEN** the instance holds the same number of database connections as with no waiting read

### Requirement: Simultaneous end
On the reference environment, each instance SHALL complete the attempts that fall due together, at a delivery's `ends_at` or as a time limit of their test elapses, each with its result, at no less than the completion rate of "Kernel performance budget", while responses saved in another delivery stay within the budgeted save latency.

#### Scenario: Examination ends
- **WHEN** 1,500 attempts per instance are open at a delivery's `ends_at`, and the load suite saves responses in another delivery at 500 per second per instance from 60 seconds before it to 60 seconds after it
- **THEN** every one of those attempts is completed with its result within 60 seconds after `ends_at`, the 99th percentile save latency is within the budget, and no save fails

#### Scenario: Time limits of a simultaneous start elapse
- **WHEN** 4,500 attempts per instance, started at 75 per second for 60 seconds in a test with one maximum time, reach it with no candidate connected, and the load suite saves responses in another delivery at 500 per second per instance meanwhile
- **THEN** every one of those attempts is completed with its result within 180 seconds after the first of them elapses, the 99th percentile save latency is within the budget, and no save fails

### Requirement: A score writes what it changes
The rows that an external score of one item writes, and their stored size, SHALL NOT grow with the other items of the attempt, with what the candidate answered, or with the scores given before, by the measure of "Saving a response has constant cost".

#### Scenario: Essays marked one by one
- **WHEN** the essays of 2,000 characters of a test of 10 and of a test of 40 are each given a score in a request of its own
- **THEN** the last score of the 40 writes as many rows as the last of the 10, of less than 10 % more bytes

### Requirement: Rows read by a candidate's request
A request for an item, and a request that changes one, SHALL read the plan rows and item sessions of only the items it returns or changes, and at most the keys of the others, which list the moves, whatever other attempts the database holds and whichever tenants its statistics were gathered from. A move or submission that ends a test part, asks for a stage, or is of a test that reads its outcomes before it ends (`specs/qti/test-processing` "Restoring some of the items") reads those of every item.

#### Scenario: Move in a linear test
- **WHEN** a candidate moves from the first item to the second of a linear test of 300 items with individual submission, whose outcome processing sums the items' scores
- **THEN** the move reads the plan rows and item sessions of those two items, and no more than the keys of the others, and stores no item session of an item the candidate has not reached

#### Scenario: Tenant absent from the statistics
- **WHEN** the database's statistics were gathered before a tenant started its first attempt, of a test of 300 items, and a candidate of that tenant then retrieves the first item and saves a response to it
- **THEN** each of the two requests reads the plan row of the first item, and no more than the keys of the others, the save by the item's place in the plan and by its key

### Requirement: Rows read beside another tenant's
No request SHALL read more rows as another tenant of its database holds more, whichever tenants' rows the database's statistics were gathered from.

#### Scenario: Small tenant beside a large one
- **WHEN** the database's statistics were gathered while one tenant held 3,000 deliveries, attempts, and events and a test that pins 3,000 items and 3,000 sections and stimuli, and no other held any, and another tenant then imports content, delivers it, reads its attempts, results, and events, and deletes the delivery and the test
- **THEN** no request of that tenant reads the rows of the first

### Requirement: Package imports within an instance's memory
An instance SHALL import or export one package at a time, the later ones waiting for the earlier as long as `specs/kernel/content-repository` "Waiting for content's turn" lets them. On the reference environment, it SHALL stay within its memory limit while clients send it package imports at once, however many they are and however far their files expand.

#### Scenario: Four packages imported at once
- **WHEN** four packages of 120 MB, each of 12 media files of 10 MB, are imported at once on one instance, and each refused with `Retry-After` is sent again after it
- **THEN** each import is answered with 201, and the instance was not ended for its memory

### Requirement: Import of the largest documents
On the reference environment, an instance that works on nothing else SHALL answer the import of a package whose documents are near the size that `specs/qti/content-model` "Size of a document" allows within 10 seconds, the time that another import waits for its turn (`specs/kernel/content-repository` "Waiting for content's turn"), though each document names every one of its elements.

#### Scenario: Largest documents of a package
- **WHEN** a client imports a package of three items, each of 90,000 elements and attributes: a table of 45,000 header cells, one cell of which names each of them five times; a choice interaction of 15,000 choices; and a match interaction of 9,000 choices on each side, the last two with every right answer in their key and their mapping
- **THEN** the import is answered with 201 within 10 seconds
