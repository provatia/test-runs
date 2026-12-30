# kernel/deliveries Specification

## Purpose

Defines the delivery, a test version made available to candidates: what it fixes, the limit of its breaks included, and how it is created, listed, updated, closed, and deleted.

## Requirements

### Requirement: Fixed content
A delivery SHALL be created from one test version and SHALL deliver exactly that version and the content it pins. Rescoring (`specs/kernel/results` "Rescoring a delivery" and "Corrected scoring of a test") is the only operation that replaces a pinned item version or the scoring of the test.

#### Scenario: Test updated after the delivery is created
- **WHEN** a new version of the test is created after a delivery was created from an earlier version
- **THEN** attempts in that delivery continue to use the earlier version

### Requirement: Deliverable content
The kernel SHALL create a delivery from any valid test, whatever QTI 3.0.1 features its content uses, with three exceptions it SHALL refuse, reporting each, besides those of `specs/kernel/adaptive-delivery`: content that holds a vendor-defined extension (`specs/qti/content-inspection` "Vendor-defined extensions are identified"), with each and its document; a `pattern-mask` or `qti-pattern-match` pattern beyond the size and complexity the runtime compiles; and a test that presents no item.

#### Scenario: Test using elective features
- **WHEN** a client creates a delivery from a test containing a portable custom interaction, a templated item, and branch rules
- **THEN** the delivery is created

#### Scenario: Vendor-defined interaction
- **WHEN** a client creates a delivery from a test in which items `q2` and `q7` each use `qti-custom-interaction`
- **THEN** the kernel refuses, identifying `q2` and `q7`, each with `qti-custom-interaction`

#### Scenario: Vendor-defined operator
- **WHEN** a client creates a delivery from a test in which the response processing of item `q4` uses `qti-custom-operator`
- **THEN** the kernel refuses, identifying `q4` and `qti-custom-operator`

#### Scenario: Selection by a vendor's algorithm
- **WHEN** a client creates a delivery from a test `planets` in which a section's `qti-selection` carries an attribute of a vendor's namespace
- **THEN** the kernel refuses, identifying `planets` and `qti-selection`

#### Scenario: Test without items
- **WHEN** a client creates a delivery from a test whose only section references no item
- **THEN** the kernel refuses, reporting that the test presents no item

#### Scenario: Response pattern beyond the runtime's bounds
- **WHEN** a client creates a delivery from a test whose item `q3` has a `pattern-mask` longer than 1,024 characters
- **THEN** the kernel refuses, identifying `q3` and reporting that the pattern is longer than the runtime compiles

### Requirement: Delivery title
A delivery SHALL have a title, which is its test's title when the client creating the delivery gives none.

#### Scenario: Default title
- **WHEN** a delivery is created without a title from a test titled "Algebra 1"
- **THEN** the delivery's title is "Algebra 1"

### Requirement: Retrieving and listing deliveries
The kernel SHALL return a delivery with its title, pinned test version, state (open or closed), review policy (`specs/kernel/review` "Review policy"), `ends_at` where it states one, CAT engines, the item versions rescorings put in the place of those it pins, the version of its test whose scoring one put in place, the rescorings accepted, and the progress of any rescoring, and SHALL list a tenant's deliveries, filterable by state and by test.

#### Scenario: Open deliveries
- **WHEN** a client lists deliveries with the state open
- **THEN** only open deliveries are returned, each with its title and review policy

#### Scenario: Deliveries of one test
- **WHEN** a tenant has three deliveries, two of them from one test, and a client lists deliveries filtered by that test
- **THEN** only those two deliveries are returned

#### Scenario: Delivery with an end
- **WHEN** a client retrieves a delivery created with the `ends_at` 2027-01-11T12:30:00Z
- **THEN** the delivery carries that `ends_at`

### Requirement: Title and order of listed deliveries
The list of deliveries SHALL be filterable by title as that of content is (`specs/kernel/content-repository` "Listing content"), and SHALL give the deliveries created last first when the request asks for them so.

#### Scenario: Open deliveries of a title, the newest first
- **WHEN** a client lists the open deliveries whose title contains `épreuve`, the newest first, in pages of 2, where "Épreuve 1", "Essay", "ÉPREUVE 2" with its accent a combining character, and "Épreuve 3" were created in this order and are open, and "Épreuve 0" is closed; and another client creates "Épreuve 4" between the two pages
- **THEN** the first page holds "Épreuve 3" and "ÉPREUVE 2", and the second "Épreuve 1"

### Requirement: Updating a delivery
The kernel SHALL let a client change a delivery's title, review policy, `ends_at`, `part_schedule` ("Schedule changed before the first start"), keys of Safe Exam Browser (`specs/kernel/safe-exam-browser` "Keys of a delivery"), and CAT engine credentials (`specs/kernel/adaptive-delivery` "CAT engine credentials given anew"), and nothing else of it, each change made on the delivery as it was read (`specs/services/api-conventions` "Changes made on what was read").

#### Scenario: Changing the title
- **WHEN** a client changes a delivery's title
- **THEN** the delivery reports the new title and its pinned test version is unchanged

#### Scenario: Changing the pinned test
- **WHEN** a client tries to change the test version of a delivery
- **THEN** the kernel refuses

#### Scenario: End moved later
- **WHEN** a client changes at 12:20 the `ends_at` of an open delivery from 12:30 to 12:45
- **THEN** an attempt of the delivery with time remaining in its test is in progress at 12:40

#### Scenario: End removed
- **WHEN** a client removes at 12:20 the `ends_at` of an open delivery, which was 12:30
- **THEN** the delivery carries no `ends_at`, and it is open at 12:40

### Requirement: Closing a delivery
The kernel SHALL close a delivery on request and at its `ends_at`. A closed delivery SHALL start no new attempt, SHALL let open attempts run to completion or to its `ends_at`, and SHALL keep all results available.

#### Scenario: Start after close
- **WHEN** a client starts an attempt in a closed delivery for a candidate with no open attempt
- **THEN** the kernel refuses

#### Scenario: Open attempt at close
- **WHEN** a delivery is closed while an attempt is open
- **THEN** that attempt continues until it is completed or its time limit elapses

#### Scenario: Results after close
- **WHEN** a client lists the results of a closed delivery in which two attempts were completed
- **THEN** both results are returned

#### Scenario: Closed before its end
- **WHEN** a delivery whose `ends_at` is 12:30:00 is closed on request at 12:00 while an attempt with 60 minutes remaining in its test is open
- **THEN** the attempt is in progress at 12:20 and completed by 12:31:00

### Requirement: Deleting a delivery
The kernel SHALL delete a delivery on request with every attempt, response, candidate file, activity trail, PNP document, and result that belongs to it, and SHALL refuse while any of its attempts is open. The delivery SHALL cease to be retrievable when the request is accepted. The removal of its data SHALL complete in the background.

#### Scenario: Delivery with completed attempts
- **WHEN** a client deletes a delivery whose attempts are all completed
- **THEN** the delivery and all its attempts, files, and results are no longer retrievable

#### Scenario: Open attempt
- **WHEN** a client deletes a delivery that has an open attempt
- **THEN** the kernel refuses

### Requirement: Completion of a delivery's removal
The kernel SHALL record a `delivery.removed` event when the removal of a deleted delivery's data completes.

#### Scenario: Removal completed
- **WHEN** a client deletes a delivery whose completed attempts hold a candidate file
- **THEN** once its data is removed, the log holds a `delivery.removed` event for the delivery, and no row or object of the delivery, its attempts, or their files remains

### Requirement: End of a delivery
A delivery MAY state `ends_at`, given when it is created or by an update, and moved by the kernel near an outage alone (`specs/kernel/outages` "Delivery's end near an outage"). At `ends_at` the kernel SHALL close the delivery and complete every attempt of it then open, a suspended one included, with the responses recorded before `ends_at`, whether or not a candidate is connected, within the time `specs/kernel/performance` "Simultaneous end" bounds.

#### Scenario: Attempts with no candidate connected
- **WHEN** a delivery's `ends_at` is 12:30:00, one of its attempts is in progress with its candidate disconnected, and another is suspended
- **THEN** by 12:31:00 both attempts are completed, each with a result, the delivery is closed, and the event log holds one `delivery.closed` event and one `attempt.completed` event for each attempt

#### Scenario: End at an instance whose computer's clock is wrong
- **WHEN** a delivery's `ends_at` passes by the database's clock, and the clock of the instance's computer is an hour behind it
- **THEN** the attempt in progress is completed

#### Scenario: Delivery without an end
- **WHEN** a delivery states no `ends_at` and an attempt of it has 20 minutes remaining in its test
- **THEN** the attempt continues until it is completed or its time limit elapses

### Requirement: Requests after the end of a delivery
A request that arrives after a delivery's `ends_at` SHALL find the end applied: the delivery closed and the attempt it concerns completed. A list of the delivery's attempts MAY show an attempt as it was until the kernel has completed it, within the time `specs/kernel/performance` "Simultaneous end" bounds. Reading the delivery once its end is applied SHALL wait for no attempt that is being completed.

#### Scenario: Response after the end
- **WHEN** a delivery's `ends_at` is 12:30:00 and a candidate whose test has 20 minutes remaining saves a response at 12:30:01
- **THEN** the kernel refuses the save as the attempt is not in progress, and the attempt is completed with a result that holds the responses saved before 12:30:00

#### Scenario: Start after the end
- **WHEN** a client starts an attempt at 12:30:01, in a delivery whose `ends_at` is 12:30:00, for a candidate whose attempt was in progress at 12:30:00
- **THEN** the kernel refuses as the delivery is closed, and that attempt is completed

#### Scenario: Suspended attempt resumed after the end
- **WHEN** a client resumes at 12:30:01 an attempt that was suspended at its delivery's `ends_at`, 12:30:00
- **THEN** the kernel refuses, and the attempt is completed

#### Scenario: Attempt read after the end
- **WHEN** a client retrieves at 12:30:01 an attempt, its trail, or its result, or a candidate follows the attempt's state, and the attempt was in progress at its delivery's `ends_at`, 12:30:00
- **THEN** the response holds the attempt as completed

#### Scenario: Delivery read while its attempts are completed
- **WHEN** a client retrieves at 12:30:05 a delivery whose `ends_at` is 12:30:00, which the kernel has closed, while an attempt of it is being completed
- **THEN** the kernel returns the delivery without waiting for the attempt

#### Scenario: Deliveries listed after an end
- **WHEN** a client lists at 12:30:01 the deliveries, those in the state open, and those in the state closed, where the `ends_at` of one is 12:30:00
- **THEN** the first list holds that delivery as closed, the second does not hold it, and the third holds it

#### Scenario: Creation repeated after the end
- **WHEN** a client creates a delivery whose `ends_at` is 12:30:00 with an idempotency key, and repeats the request at 12:30:01
- **THEN** the kernel returns the same delivery, closed

#### Scenario: Closing after the end
- **WHEN** a client closes at 12:30:01 a delivery whose `ends_at` is 12:30:00
- **THEN** the delivery is closed, and its one `delivery.closed` event names the kernel as its actor

#### Scenario: File read after the end
- **WHEN** a candidate downloads at 12:30:01 a file they uploaded in an attempt that was suspended at its delivery's `ends_at`, 12:30:00
- **THEN** the kernel returns the file, as of a completed attempt

### Requirement: Valid end of a delivery
The kernel SHALL refuse, when a delivery is created and when it is changed, an `ends_at` that is not in the future or not before the year 9999, and SHALL refuse a change to an `ends_at` that has passed and to the `ends_at` of a closed delivery.

#### Scenario: Delivery created with an end in the past
- **WHEN** a client creates a delivery with an `ends_at` 1 minute before the request
- **THEN** the kernel refuses with 422, naming `ends_at`

#### Scenario: End in the past
- **WHEN** a client changes a delivery's `ends_at` to a time 1 minute before the request
- **THEN** the kernel refuses with 422, naming `ends_at`

#### Scenario: End given to an instance whose computer's clock is wrong
- **WHEN** a client changes a delivery's `ends_at` to a time 30 minutes past by the database's clock, at an instance whose computer's clock is an hour behind it, and to a time 30 minutes ahead by it, at an instance whose computer's clock is an hour ahead of it
- **THEN** the kernel refuses the first with 422, naming `ends_at`, and changes the end to the second

#### Scenario: End in the year 9999
- **WHEN** a client creates a delivery with the `ends_at` 9999-12-31T23:59:59Z, and then one with the `ends_at` 9998-12-31T23:59:59Z, in which a candidate waits 1 second for a change
- **THEN** the kernel refuses the first with 422, naming `ends_at`, and the wait in the second ends with the attempt in progress

#### Scenario: End that has passed
- **WHEN** a client changes at 12:30:20 a delivery's `ends_at` from 12:30:00 to 12:45:00
- **THEN** the kernel refuses, and every attempt that was open at 12:30:00 is completed

#### Scenario: End of a closed delivery
- **WHEN** a client changes the `ends_at` of a delivery that was closed on request before it
- **THEN** the kernel refuses

### Requirement: End that waits for every answer
A delivery SHALL carry `end_waits_for_answers`, whether a candidate's end waits for every answer (`specs/kernel/candidate-session` "End that waits for every answer"), `false` unless its client states otherwise.

#### Scenario: Delivery whose end waits
- **WHEN** a client creates a delivery whose `end_waits_for_answers` is true, and retrieves it
- **THEN** the delivery carries `end_waits_for_answers` true

#### Scenario: Delivery that states nothing of the end
- **WHEN** a client creates a delivery without `end_waits_for_answers`, and retrieves it
- **THEN** the delivery carries `end_waits_for_answers` false

### Requirement: Time warning minutes
A delivery SHALL carry `time_warning_minutes`, the minutes before the end of a time limit at which its candidates are warned, a whole number from 1 to 60, 5 unless its client states another, and the kernel SHALL refuse a value out of range with 422, naming `/time_warning_minutes`, and create no delivery.

#### Scenario: Delivery that warns at one minute
- **WHEN** a client creates a delivery whose `time_warning_minutes` is 1, and retrieves it
- **THEN** the delivery carries `time_warning_minutes` 1

#### Scenario: Delivery that states no warning
- **WHEN** a client creates a delivery without `time_warning_minutes`, and retrieves it
- **THEN** the delivery carries `time_warning_minutes` 5

#### Scenario: Warning out of range
- **WHEN** a client creates a delivery whose `time_warning_minutes` is 61
- **THEN** the kernel refuses with 422, naming `/time_warning_minutes`, and creates no delivery

### Requirement: Breaks of a delivery limited
A delivery MAY state `break_seconds`, from 0 to 86,400, given when it is created: the time the breaks of one attempt may take together (`specs/kernel/breaks` "Limit of breaks"). A delivery that states none SHALL limit breaks by the attempt's end alone, and one that states 0 SHALL allow none.

#### Scenario: Limit out of range
- **WHEN** a client creates a delivery with `break_seconds` 86,401
- **THEN** the kernel refuses with 422, naming `/break_seconds`

#### Scenario: Limit of 0
- **WHEN** a candidate whose PNP document gives `breaks` as true asks for a break in a delivery that states `break_seconds` 0
- **THEN** the kernel refuses with 409 and the code `breaks_used_up`

### Requirement: Answers final when chosen
A delivery SHALL carry `answers_final_when_chosen`, whether the first option a candidate chooses in a question of one choice is their final answer (`specs/kernel/candidate-session` "Answer final once chosen"), `false` unless its client states otherwise.

#### Scenario: Delivery whose answers are final when chosen
- **WHEN** a client creates a delivery whose `answers_final_when_chosen` is true, and retrieves it
- **THEN** the delivery carries `answers_final_when_chosen` true

#### Scenario: Delivery that states nothing of final answers
- **WHEN** a client creates a delivery without `answers_final_when_chosen`, and retrieves it
- **THEN** the delivery carries `answers_final_when_chosen` false

### Requirement: Schedule of test parts
A delivery MAY carry a `part_schedule` that gives each test part of its test, in the test's order, an `opens_at` and a `closes_at` (`specs/kernel/candidate-session` "Test part awaiting its opening" and those after it). The kernel SHALL refuse with 422, naming the member, a schedule of more than 100 test parts, one that does not name every test part of the test in the test's order, a `closes_at` that is not after its `opens_at`, or an `opens_at` before the `closes_at` of the part before it.

#### Scenario: Subtests on the clock
- **WHEN** a client creates a delivery of a test of the parts `math` and `english` with the schedule `math` from 2027-03-14T01:30:00Z to 02:25:00Z and `english` from 02:25:00Z to 02:55:00Z, and retrieves it
- **THEN** the delivery carries that schedule

#### Scenario: Part left out of the schedule
- **WHEN** a client creates a delivery of that test with a schedule that gives times to `math` alone
- **THEN** the kernel refuses with 422, naming `/part_schedule`, and creates no delivery

#### Scenario: Parts that overlap
- **WHEN** a client creates a delivery of that test whose schedule opens `english` at 02:20:00Z, before `math` closes at 02:25:00Z
- **THEN** the kernel refuses with 422, naming `/part_schedule/1/opens_at`, and creates no delivery

### Requirement: Schedule changed before the first start
The kernel SHALL change a delivery's `part_schedule` by an update while no attempt of the delivery has started, under the checks of "Schedule of test parts", and SHALL refuse a change after the first start with 409 and the code `attempt_started`.

#### Scenario: Examination moved to the next day
- **WHEN** a client updates the schedule of a delivery no attempt of which has started, moving each part by 24 hours
- **THEN** the delivery carries the new schedule, and an attempt started the next day begins in its first part

#### Scenario: Schedule changed after a start
- **WHEN** a client updates the schedule of a delivery one attempt of which has started
- **THEN** the kernel refuses with 409 and the code `attempt_started`, and the delivery keeps its schedule
