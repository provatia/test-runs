# platform/performance Specification

## Purpose

Defines the budgets the assessment platform keeps when the candidates of an examination arrive together, entering access codes, waiting, and being admitted at once, and when they finish together.

## Requirements

### Requirement: Reference environment of the assessment platform
The assessment platform's performance requirements SHALL be measured on the reference environment of `specs/kernel/performance` "Reference environment" with, added to it, two instances of the assessment platform, each limited to 0.5 CPUs and 256 MiB, and one PostgreSQL for them limited to 0.5 CPUs and 512 MiB. A requirement of one instance is measured on the first.

#### Scenario: Limits of the running environment
- **WHEN** the reference environment is running with the assessment platform
- **THEN** the container runtime reports 4 CPUs, each of the assessment platform's 2 instances a limit of 0.5 CPUs and 256 MiB, and its PostgreSQL 0.5 CPUs and 512 MiB

### Requirement: Entry budget
On the reference environment, the instance SHALL accept access codes at 75 a second for 60 seconds from the first second, with no failed request and with a 99th percentile latency of at most 50 ms.

#### Scenario: Candidates arrive together
- **WHEN** the load suite enters the access codes of 4,500 entries of one examination at 75 a second for 60 seconds
- **THEN** every entry is `waiting`, no request failed, and the 99th percentile latency is at most 50 ms

### Requirement: Admitting an examination room
On the reference environment, admitting every waiting entry of an examination with 1,000 waiting entries SHALL show each of the 1,000 candidates the start page within 15 seconds of the request, and the 1,000 starts that follow, all made within the same 10 seconds, SHALL each be answered within 5 seconds of its request with a candidate session token the kernel accepts, with no failed admission and no failed start.

#### Scenario: A thousand candidates admitted at once
- **WHEN** 1,000 entries wait, each with an open waiting request, an invigilator admits every waiting entry, and the 1,000 candidates press Start within the same 10 seconds
- **THEN** within 15 seconds each of the 1,000 waiting requests has returned the entry admitted, and each start is answered within 5 seconds with a candidate session token the kernel accepts, with no failed request

### Requirement: A room that finishes together
On the reference environment, when the examination of a room of 1,000 candidates admitted together reaches its `ends_at`, or an invigilator closes it, either of which completes every attempt still open with the responses saved before it, each candidate's request for their attempt's state SHALL report the attempt completed, so that their end page shows, and the examination's entries SHALL show all 1,000 attempts completed, within 60 seconds after `ends_at` or the close, with no failed request.

#### Scenario: A thousand candidates finish at once
- **WHEN** 1,000 candidates admitted together each hold a waiting request for their attempt's state as the examination's `ends_at` passes
- **THEN** within 60 seconds after `ends_at` each of the 1,000 waiting requests has returned the attempt completed, the examination's entries show each attempt completed, and no request failed

### Requirement: End pages after a close
On the reference environment, after an invigilator closes the examination of a room of 1,000 candidates admitted together, each end page, with a waiting request for its entry, SHALL read that the attempt ended with the examination, so that it says the examination is over, within 60 seconds after the close, with no failed request.

#### Scenario: A thousand candidates closed at once
- **WHEN** 1,000 candidates admitted together each hold a waiting request for their attempt's state as an invigilator closes the examination
- **THEN** within 60 seconds after the close each of the 1,000 waiting requests has returned the attempt completed, each of the 1,000 end pages, with a waiting request for its entry, has read that the attempt ended with the examination, the examination's entries show each attempt completed, and no request failed

### Requirement: Admission reaches the waiting candidate
A candidate's waiting request SHALL return within 1 second of the admission or refusal of its entry taking effect, whichever instance holds the request.

#### Scenario: Single admission
- **WHEN** an invigilator admits one waiting entry while 1,000 waiting requests are open
- **THEN** that entry's waiting request returns within 1 second of the admission's response

#### Scenario: Single refusal
- **WHEN** an invigilator refuses one waiting entry while 1,000 waiting requests are open
- **THEN** that entry's waiting request returns the refusal within 1 second of the refusal's response

#### Scenario: Request held by another instance
- **WHEN** an invigilator admits or refuses, through one instance, a waiting entry whose waiting request the other instance holds
- **THEN** that waiting request returns within 1 second of the response

### Requirement: Waiting requests use no database connections
A candidate's open waiting request SHALL hold no database connection while it waits.

#### Scenario: More waiting requests than connections
- **WHEN** 1,000 waiting requests are open on an instance whose database pool has 10 connections
- **THEN** a staff request made meanwhile is answered within the time it takes with no waiting request open

### Requirement: Saves beside another organisation's reading
On the reference environment, the saves of one organisation's candidates SHALL keep the budget of `specs/kernel/performance` "Kernel performance budget" while one address keeps 2,000 requests for the results of another organisation open; the instance that answers these SHALL stay within its memory, and SHALL answer every list of a third organisation's results.

#### Scenario: Lists and exports without a pause
- **WHEN** the candidates of one organisation save 500 responses a second, and one address keeps 2,000 lists and exports of another organisation's results open for 5 minutes
- **THEN** the 99th percentile latency of the saves is at most 30 ms, and none of them fails

#### Scenario: A third organisation beside them
- **WHEN** a third organisation's staff read a list of its results a second after each is answered, beside those 2,000 lists and exports
- **THEN** each of these lists is answered with 200, and the instance runs to the end

### Requirement: Cohort scores of a large examination
On the reference environment, the cohort scores of an examination of 1,000 completed attempts SHALL be computed and written within 60 seconds, and a computation SHALL make no more requests to the kernel than one for each 100 scores, or fewer, that it writes to an attempt and one for each page of results it reads.

#### Scenario: Cohort scores at two sizes
- **WHEN** one `standardised` cohort score is computed for an examination of 100 completed attempts, and then for one of 1,000
- **THEN** each computation writes every score within 60 seconds, the first with at most 100 requests to write and the second with at most 1,000, besides one request for each page of results read

#### Scenario: One and several cohort scores
- **WHEN** 1 cohort score is computed for an examination of 100 completed attempts, and then 23, as TKA states
- **THEN** each computation makes the same requests to the kernel, and each result gains one revision

### Requirement: Ranks read at any size
A page of an examination's results and a candidate's reading of their results SHALL make the same requests to the kernel in an examination that ranks 101 entries as in one that ranks 1: the ranks are kept as they were last computed, and their reading asks the kernel for no other entry's result.

#### Scenario: Rank read at two sizes
- **WHEN** an administrator reads a page of one entry's results, and a candidate their results with their rank, in a closed examination that ranks 1 entry, and then in one that ranks 101
- **THEN** each reading makes the same requests to the kernel at both sizes

### Requirement: Events of an examination that ranks
Applying a page of the kernel's events SHALL read no result kept of an examination that ranks, however many entries it has, so that the other events of its organisation do not wait for its ranks.

#### Scenario: Completions in an examination that ranks
- **WHEN** the assessment platform applies a page of 1 completed attempt of an examination that ranks, and then a page of 10 of another
- **THEN** it applies each with the same statements to its database, none of which reads the outcomes kept of an attempt

### Requirement: Requests for a completed attempt
The assessment platform SHALL make no more requests to the kernel for a completed attempt with 36 items that await a mark than for one with 1, once it holds the descriptions of the items.

#### Scenario: Attempt of 36 responses to mark
- **WHEN** an attempt with 36 items that a person marks is completed, and one with 1
- **THEN** the assessment platform makes the same requests to the kernel for each, and each item has a response to mark
