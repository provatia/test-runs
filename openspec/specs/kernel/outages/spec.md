# kernel/outages Specification

## Purpose

Defines what the kernel makes of a time in which none of its instances served: how it learns of it, what the candidates have of it, and whom it tells.

## Requirements

### Requirement: Outage recorded
Every kernel instance that can change an attempt SHALL note so in the database every 5 seconds, but none SHALL while the database's disk is full. The kernel SHALL record as an outage each time of more than 15 seconds without a note, from the last note before it to the first after it. A database's clock that is set forward while an instance serves SHALL count as such a time, and the kernel's log SHALL name it as the other cause. A kernel that never served SHALL record none.

#### Scenario: Every instance stopped
- **WHEN** the one instance of a kernel is killed at 09:00:00, and started again at 09:02:00
- **THEN** one outage is recorded, which began within the 5 seconds before 09:00:00 and ended as the instance served again

#### Scenario: Database that answers no instance
- **WHEN** the database answers neither of two instances for 40 seconds
- **THEN** one outage is recorded once it answers

#### Scenario: Full disk of the database
- **WHEN** a candidate has 20 minutes left, and the disk of the kernel's database is full for 3 minutes, in which small changes are still written and answers are not
- **THEN** one outage of those 3 minutes is recorded once there is room, and the candidate has 20 minutes left

#### Scenario: One of two instances stands still
- **WHEN** the machine of one of two instances stands still for 40 seconds and goes on
- **THEN** no outage is recorded, and the candidates' time has run on

#### Scenario: Database's clock set forward
- **WHEN** a candidate has 20 minutes left in a delivery that ends in 30, and the database's clock is set forward by an hour while an instance serves
- **THEN** one outage of that hour is recorded, the candidate has 20 minutes left, the delivery ends an hour later by the clock, and the kernel's one `warning` of it names the clock too

#### Scenario: Restart within 15 seconds
- **WHEN** the one instance of a kernel is stopped 2 seconds after a note, and notes that it serves 12 seconds after that note
- **THEN** no outage is recorded, and the candidates' time has run on

#### Scenario: Instance of two started again and again
- **WHEN** one of two instances is killed and started again three times within a minute, while the other serves
- **THEN** no outage is recorded, and the candidates' time has run on

#### Scenario: Instance asked for more than it serves
- **WHEN** the one instance of a kernel is asked for twice as much as it serves for a minute
- **THEN** it goes on noting that it serves, and no outage is recorded

#### Scenario: First start
- **WHEN** an instance serves for the first time, an hour after the migration
- **THEN** no outage is recorded

### Requirement: Restarts one after the other
The kernel SHALL also record as an outage a time of more than 6 seconds without a note that ends with the first note of an instance, where another such time ended less than 5 minutes before, so that restarts one after the other do not each cost the candidates their time.

#### Scenario: Kernel that crashes again and again
- **WHEN** the one instance of a kernel is killed three times, each time 2 seconds after a note, and notes that it serves 12 seconds after that note
- **THEN** no outage is recorded of the first 12 seconds, one of the second, and one of the third, through both of which the candidates' time stood still

#### Scenario: Restart 5 minutes after another
- **WHEN** the one instance of a kernel notes 12 seconds after its last note that it serves, and once more 6 minutes later
- **THEN** no outage is recorded

### Requirement: Nothing decided before the record
While more than 15 seconds have passed since the last note, the kernel SHALL refuse a request whose answer depends on its clock with 503 and the code `temporarily_unavailable`, and SHALL end nothing, whatever deadline has passed, until the next note has recorded the outage. The readiness of an instance (`specs/services/operations` "Health reporting") SHALL need a note of its own no older than that.

#### Scenario: Request to an instance that stood still
- **WHEN** the one instance of a kernel stands still for 40 seconds, and the first thing it handles as it goes on is the save of a candidate who had 20 seconds left
- **THEN** it refuses the save with 503 and `temporarily_unavailable`, and records it when it is repeated after the next note, with 20 seconds left and the outage once in the attempt's trail

### Requirement: Time during an outage
The time of every timed unit of an attempt in progress SHALL stand still during an outage, and a scheduled test part close later for it, as during a suspension from its beginning to its end (`specs/kernel/candidate-session` "Kernel-enforced time"). The first answer after the outage SHALL report the time that was left, and neither a request nor the passage of time SHALL end anything for the time the outage took.

#### Scenario: First answer after an outage
- **WHEN** a candidate has 20 minutes left in the test and 5 in their section as an outage of 10 minutes begins, and reads the attempt's state after it
- **THEN** the answer reports 20 and 5 minutes left

#### Scenario: Answer given during an outage
- **WHEN** a candidate has 30 seconds left as an outage of 2 minutes begins, chooses an answer 10 seconds later, and the save reaches the kernel once it serves again
- **THEN** the kernel records the answer, and reports 30 seconds left

#### Scenario: Time that was up before the outage
- **WHEN** a section's time elapses 1 second before an outage begins, and nothing has applied it by then
- **THEN** the section ends at the moment its time elapsed, and the test's time stands still during the outage

#### Scenario: Two outages without a request between them
- **WHEN** a candidate with 20 minutes left sends nothing through two outages of 2 and 3 minutes, 1 minute apart
- **THEN** 19 minutes are left after the second

#### Scenario: Suspension longer than the outage
- **WHEN** a client suspends an attempt with 20 minutes left, an outage of 10 minutes passes, and the client resumes it
- **THEN** 20 minutes are left, and the attempt's trail tells of no outage

#### Scenario: Suspension that ended in the last seconds served
- **WHEN** a client resumes an attempt with 20 minutes left 3 seconds after the last note, the kernel stops, and an outage of 10 minutes passes
- **THEN** 20 minutes are left, and the trail says that the attempt stood still from the resumption on

#### Scenario: Stage awaited during an outage
- **WHEN** an attempt awaits a stage in a scheduled test part from a CAT engine, whose calls have failed for 4 minutes, and an outage of 30 minutes passes
- **THEN** the kernel calls the engine for 6 more minutes before it cuts the section short, and by then the section's time has stood still, and 10 minutes of the part have passed

#### Scenario: Backup restored
- **WHEN** an installation is backed up while a candidate has 20 minutes left, and the backup is restored and served 2 hours later
- **THEN** 20 minutes are left

### Requirement: Scheduled part for whoever starts after an outage
For an attempt that starts after an outage, a scheduled test part SHALL close later by as long as the outage lasted from the part's `opens_at` on, if it began before the part closed, so that whoever could not start during the outage has the time of those who had.

#### Scenario: Start after an outage in a scheduled part
- **WHEN** `math` is scheduled from 09:00:00 to 10:00:00 and `english` from 10:00:00 to 11:00:00, an outage lasts from 09:50:00 to 10:20:00, and a candidate starts at 10:20:00
- **THEN** the attempt begins in `math` with 10 minutes left, and has the 60 minutes of `english` after it

#### Scenario: Start after a part that an outage lengthened
- **WHEN** another candidate of that delivery starts at 10:35:00
- **THEN** the attempt begins in `english` with 45 minutes left

### Requirement: Moments an outage leaves
An outage SHALL move neither the opening of a scheduled test part nor the moment at which a break reaches its limit. A candidate who awaited a part that opened during the outage SHALL enter it, and the time of an attempt whose break ended during the outage SHALL run, from the end of the outage.

#### Scenario: Part that opened during an outage
- **WHEN** a candidate awaits a test part that opens at 10:00:00 and allows 30 minutes, and an outage lasts from 09:55:00 to 10:10:00
- **THEN** the candidate is at the part's first item from 10:10:00 on, with 30 minutes left

#### Scenario: Break that reached its limit during an outage
- **WHEN** a candidate with 20 minutes left is on a break that reaches its limit at 10:00:00, and an outage lasts from 09:55:00 to 10:10:00
- **THEN** the attempt is in progress with 20 minutes left at 10:10:00, and its trail says that the break ended at 10:00:00

### Requirement: Delivery's end near an outage
Where a delivery has an open attempt, and its `ends_at` falls within an outage or less than 24 hours after it, the kernel SHALL move it by as long as the outage lasted, before it closes the delivery or completes an attempt, and SHALL record `delivery.updated` with itself as the actor. Every other end SHALL stay, for a client to move.

#### Scenario: End during an outage
- **WHEN** a delivery with an attempt in progress ends at 12:00:00, and an outage lasts from 11:50:00 to 12:20:00
- **THEN** the delivery's `ends_at` is 12:30:00, which one `delivery.updated` event of the kernel gives, and the attempt is completed then

#### Scenario: End within the day after an outage
- **WHEN** two deliveries with an attempt in progress end at 12:19:59 and at 12:20:00 on the next day, and an outage lasts from 11:50:00 to 12:20:00
- **THEN** the first ends at 12:49:59, and the second at 12:20:00

#### Scenario: Delivery without an open attempt
- **WHEN** nobody has started an attempt of a delivery that ends at 12:00:00, and an outage lasts from 11:50:00 to 12:20:00
- **THEN** the delivery is closed as of 12:00:00

#### Scenario: Closed delivery with an open attempt
- **WHEN** a client has closed a delivery that ends at 12:00:00, one of its attempts is in progress, and an outage lasts from 11:50:00 to 12:20:00
- **THEN** the attempt is completed at 12:30:00

### Requirement: Outage told
The kernel SHALL tell of an outage in the trail of each attempt whose time stood still, by a suspension and a resumption of its own with the reason `outage` and the moments between which it did; in the event log of every tenant, by one `outage.ended` event; and in its own log, by one `warning` that says what is left to staff; the last two with when it began and ended. It SHALL record no event of a suspension or resumption for it.

#### Scenario: Attempts and tenants told
- **WHEN** an outage passes while each of two tenants has an attempt in progress and a third has none, and each candidate goes on
- **THEN** each trail holds one suspension and one resumption with the reason `outage`, the event log of each of the three one `outage.ended` event and no `attempt.suspended`, and the kernel's log one `warning` that counts 2 attempts in progress
