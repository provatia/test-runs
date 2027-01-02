# platform/outages Specification

## Purpose

Defines what the assessment platform makes of a time in which none of its instances served, and of one in which the kernel did not: which hours of an examination move, what waits until they have, and what staff read of it.

## Requirements

### Requirement: Outage of the assessment platform
The assessment platform SHALL note its instances' service, find its outages, and judge its readiness as the kernel does (`specs/kernel/outages`), and SHALL say in its log, by one `warning`, when each began and ended and how many examinations it moved. While more than 15 seconds have passed since the last note, it SHALL refuse a request that an examination's hours decide with 503 and the code `temporarily_unavailable`, and close no examination.

#### Scenario: Full disk of the database
- **WHEN** an examination admits candidates until 10:00, and the disk of the platform's database is full from 09:10 to 09:30
- **THEN** a code entered at 09:20 is refused with 503 and `temporarily_unavailable`, `/health/ready` answers 503 then, and the examination admits until 10:20

#### Scenario: Restart
- **WHEN** the one instance of the assessment platform is stopped, and serves again 8 seconds later
- **THEN** no hour of an examination moves

#### Scenario: Restarts one after the other
- **WHEN** the one instance of the assessment platform is stopped three times within a minute, and serves again 8 seconds later each time
- **THEN** the hours of an examination that is open stay after the first, and move after the second and after the third

#### Scenario: Database's clock set forward
- **WHEN** an examination closes in 30 minutes, and the clock of the platform's database is set forward by an hour while an instance serves
- **THEN** the examination closes an hour later by the clock, and the platform's one `warning` of it names the clock too

#### Scenario: Code entered before the outage is recorded
- **WHEN** an examination's admission ended during an outage, and a candidate enters their access code before the next note
- **THEN** the platform refuses it with 503 and `temporarily_unavailable`, and accepts it when it is entered again after the note

### Requirement: Hours near an outage
Where a published examination, or a room of it with hours of its own, opened before an outage of the assessment platform ended, its `closes_at` SHALL move by as long as the outage lasted from its `opens_at` on, if it falls within the outage or less than 24 hours after it, and so SHALL the examination's `ends_at`; a room closes no later than its examination. No `opens_at` SHALL move. The platform SHALL give the kernel each end it moved, and record `examination.changed` with itself as the actor.

#### Scenario: Outage during an examination
- **WHEN** an examination admits candidates from 09:00 to 10:00 and ends at 10:30, its room "Aula" admits until 09:40, and an outage lasts from 09:10 to 09:30
- **THEN** the examination admits until 10:20 and ends at 10:50, as its delivery does, and "Aula" admits until 10:00

#### Scenario: Room that has not opened
- **WHEN** the room "Library" of that examination admits from 09:45 to 10:00
- **THEN** its hours stay

#### Scenario: Server started after the examination opened
- **WHEN** an examination admits candidates from 07:30 to 09:30 and ends at 10:00, and an outage lasts from 17:00 on the day before to 07:40
- **THEN** the examination admits until 09:40 and ends at 10:10

#### Scenario: Change of the end lost before an outage
- **WHEN** staff change the end of an examination, the change never reaches the kernel, and an outage of the platform of 20 minutes follows
- **THEN** the examination ends 20 minutes later, as its delivery does

### Requirement: Outage of the kernel alone
Where the kernel has moved the end of a delivery after an outage of its own (`specs/kernel/outages` "Delivery's end near an outage"), the examination SHALL end when its delivery does. Of an end that the kernel moved and one that the assessment platform moved, the later SHALL stand for both. A delivery that closed meanwhile takes no end: the examination closes, and ends when it did.

#### Scenario: Outage of the kernel alone
- **WHEN** the kernel alone does not serve from 11:50 to 12:20, while a candidate writes in an examination that ends at 12:00
- **THEN** the examination ends at 12:30, and its hours of admission stay

#### Scenario: Examination that ended while the kernel served
- **WHEN** the platform alone does not serve from 11:50 to 12:20, and an examination ends at 12:00
- **THEN** the examination ends at 12:00, and admits nobody after it

### Requirement: Outage told to staff
An examination SHALL state in `outages` each outage of the kernel between its opening and its close, and the staff interface SHALL say on the page of the examination, of its rooms, and of its invigilation, and in its report and that of a room in whose hours it fell, from when to when Provatia could not be reached, and that the time of everyone who was writing stood still.

#### Scenario: Invigilation after an outage
- **WHEN** an invigilator opens the invigilation of an examination after an outage of the kernel from 11:50 to 12:20
- **THEN** it says that Provatia could not be reached from 11:50 to 12:20, and that the time of everyone who was writing stood still

#### Scenario: Report after an outage
- **WHEN** staff open the report of an examination, closed, with two rooms, in the hours of one of which the kernel did not serve from 11:50 to 12:20
- **THEN** the report of the whole and of that room say so, and that of the other room does not
