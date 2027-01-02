# platform/events Specification

## Purpose

Defines the ordered event log of an organisation, through which a client such as a proctoring service, a notification relay, or a scoring engine follows what happens in the assessment platform.

## Requirements

### Requirement: Event log
The assessment platform SHALL record an immutable event for every change of state that has an event type, carrying its type, its time, its actor (a staff member or a platform credential, by identifier; the candidate; the operator; or the assessment platform), and the identifier and state of the resource concerned.

#### Scenario: Admission by an invigilator
- **WHEN** the invigilator `stf_01` admits the entry `ent_07`, which has made no attempt
- **THEN** the log gains an `entry.admitted` event naming `stf_01` as its actor and holding the entry `ent_07` in the state `admitted` with no attempt

#### Scenario: Automatic admission
- **WHEN** a candidate enters the access code of the entry `ent_08` of an examination that admits automatically
- **THEN** the log gains an `entry.admitted` event naming the candidate as its actor, and no `entry.waiting` event

#### Scenario: Close at the end
- **WHEN** an examination closes because its `ends_at` is reached
- **THEN** the `examination.closed` event names the assessment platform as its actor

### Requirement: Event types
The event types of candidate records, examinations, and entries SHALL be `candidate.created`, `candidate.changed`, `candidate.erased`, `examination.created`, `examination.changed`, `examination.published`, `examination.closed`, `examination.rescored`, `examination.deleted`, `entry.added`, `entry.deleted`, `entry.withdrawn`, `entry.reinstated`, `entry.waiting`, `entry.admitted`, `entry.refused`, and `entry.completed`, each recorded by the change its name describes.

#### Scenario: Readmission
- **WHEN** a candidate whose attempt is in progress enters the access code on a second computer and is admitted
- **THEN** the log gains `entry.waiting` and then `entry.admitted` for the entry, both naming the same attempt

### Requirement: Event types of incidents, marking, and results
The event types of incidents, marking, and results SHALL be `incident.recorded`, `response.created`, `response.awaiting_adjudication`, `response.settled`, `response.reopened`, when marks of it count no more and it awaits another, `score.corrected`, `result.cancelled`, and `results.released`, each recorded by the change its name describes.

#### Scenario: Response settled by two equal marks
- **WHEN** the second marker of a response records the value the first recorded
- **THEN** the log gains one `response.settled` event for the response and no `response.awaiting_adjudication` event

#### Scenario: Result cancelled by its candidate
- **WHEN** the candidate of the entry `ent_07` cancels the result of the attempt `att_03`
- **THEN** the log gains one `result.cancelled` event naming the candidate as its actor and holding the entry and the attempt, and no outcome, and gains no other once they cancel it again on a score that has changed since

#### Scenario: Release at completion
- **WHEN** the assessment platform releases an entry as its attempt ends, in an examination whose results are released `at_completion`
- **THEN** the log gains a `results.released` event naming the assessment platform as its actor and holding the entry

### Requirement: Time of an intervention
The event of an intervention in an entry's attempt SHALL hold when it was asked for, as `asked_at`: one whose answer from the kernel was lost (`specs/platform/invigilation` "Intervention whose answer is lost") is recorded later than it was made.

#### Scenario: Suspension recorded after the resumption
- **WHEN** the kernel's answer to a suspension is lost, the invigilator resumes the attempt, and the suspension is recorded two minutes later
- **THEN** the log holds the `attempt.suspended` event after the `attempt.resumed` one, with an earlier `asked_at`

### Requirement: Event types of content, interventions, and final results
The log SHALL also hold `content.versioned` and `content.deleted`, recorded when an import, an assembly, or a deletion creates a content version or deletes a content object; `attempt.started`, `attempt.suspended`, `attempt.resumed`, `attempt.time_granted`, and `attempt.terminated`, recorded by a start and each intervention in an entry's attempt; `attempt.termination_lifted`; and those of "Events of final results". The log SHALL hold an event of no other type.

#### Scenario: Package imported
- **WHEN** an author imports a package of 3 items
- **THEN** the log gains 3 `content.versioned` events, each naming the author as its actor and holding the content object's kind, QTI identifier, and version

#### Scenario: Attempt started
- **WHEN** the candidate of the admitted entry `ent_07` presses Start, and the start is repeated after its answer is lost
- **THEN** the log gains one `attempt.started` event, naming the candidate as its actor and holding the entry and the attempt's identifier

#### Scenario: Examination suspended
- **WHEN** an invigilator suspends an examination with 28 attempts in progress and then resumes it
- **THEN** the log gains 28 `attempt.suspended` and then 28 `attempt.resumed` events, each holding its entry and attempt

#### Scenario: Attempt terminated
- **WHEN** an invigilator terminates the attempt of an entry
- **THEN** the log gains one `attempt.terminated` event naming the invigilator as its actor and holding the entry and the attempt

### Requirement: Events of final results
The log SHALL gain a `result.finalized` event when a result becomes final, for the first time or again, and a `result.revised` when one it last said to be final holds other outcomes or awaits a score again, whatever changed it. Each SHALL name the assessment platform as its actor, and hold the examination, entry, attempt, and revision. It SHALL say nothing of a cancelled result until that is kept, or while the examination is rescored, cohort scores are computed, or a score goes to the kernel.

#### Scenario: Last mark of an attempt
- **WHEN** the one response to mark of an attempt is settled
- **THEN** the log gains one `result.finalized` event holding the entry, the attempt, and the revision, and no outcome

#### Scenario: Score from elsewhere changed after the release
- **WHEN** an administrator changes a score from elsewhere of a final result from 350 to 450
- **THEN** the log gains one `result.revised` event for the result

#### Scenario: Corrected key that decides one of two results
- **WHEN** an examination with two final results is rescored with a corrected key, which gives the first another score and the second the score it had
- **THEN** the log gains one `result.revised` event, for the first

#### Scenario: Mark corrected where scores are standardised
- **WHEN** the mark of one of three released results with a `standardised` cohort score is corrected
- **THEN** the log gains one `result.revised` event, for that result, once its cohort score is computed again

#### Scenario: Mark let go by a rescoring
- **WHEN** a rescoring lets go the marks of three final results with a `standardised` cohort score, and the responses are then marked again
- **THEN** the log gains one `response.reopened` event for each response and one `result.revised` for each result, and, once the cohort scores are computed again, one `result.finalized` for each

#### Scenario: Cancelled result kept after all
- **WHEN** a candidate cancels a final result, a rescoring gives them a point, and they keep it after all
- **THEN** the log gains a second `result.finalized` event for the attempt, after that of `result.cancelled`

### Requirement: Events and state change together
An event SHALL be recorded if and only if the change it describes took effect. Once the log holds the `examination.deleted` of an examination, it SHALL gain no event of the examination, of an entry of it, or of an attempt, a response, a result, or an incident of one.

#### Scenario: Refused publication
- **WHEN** a request to publish an examination is refused because the kernel refuses its delivery
- **THEN** the log gains no `examination.published` event

#### Scenario: End of an attempt learnt of as its examination is deleted
- **WHEN** the assessment platform learns that the kernel completed an attempt while the deletion of its examination is stored
- **THEN** the log gains no `entry.completed`, `results.released`, or `response.created` event after `examination.deleted`, and the kernel's later events are followed

### Requirement: Events hold no secret and no name
An event SHALL hold identifiers and states, and SHALL hold no candidate's name or reference, no access code, entry token, or candidate session token, no mark's value, and no content.

#### Scenario: Candidate record created
- **WHEN** an invigilator creates a candidate record named "Budi Santoso" with the reference `2027-0042`
- **THEN** the `candidate.created` event holds the candidate record's identifier and holds neither "Budi Santoso" nor `2027-0042`

#### Scenario: Response settled
- **WHEN** a response is settled with the score 4
- **THEN** the `response.settled` event names the response and its examination and does not hold 4

### Requirement: Ordered retrieval
The assessment platform SHALL return to a request with `events:read` the events of its organisation after a position the client gives, in the order they were recorded, each with its position, and from the first event kept when the client gives none, with the position to read after next.

#### Scenario: Following from a stored position
- **WHEN** a client reads 3 events, stores the position of the third, and reads again after 2 more are recorded
- **THEN** the second read returns those 2 events, in order

### Requirement: Repeatable reads
Reading the events after a position SHALL return the same events in the same order each time, followed by any recorded since, or be refused as "Events kept for 90 days" states.

#### Scenario: Same position read twice
- **WHEN** a client reads the events after a position twice, 1 minute apart, and 1 event was recorded between the reads
- **THEN** the second read returns the events of the first in the same order, followed by the new one

### Requirement: Events kept for 90 days
The assessment platform SHALL keep an event for 90 days after it was recorded, and then delete it, the earliest of an organisation first. It SHALL refuse a read after a position that a deleted event follows with 410 and the code `position_expired`, returning no event, and SHALL give in the refusal the position of the log's last event, so that a client that then reads the resources again, and the events after that position, misses no change.

#### Scenario: Position before the events kept
- **WHEN** the first 2 of an organisation's 3 events are deleted, and a client reads after the position of the first
- **THEN** the assessment platform refuses with 410 and `position_expired`, and the refusal gives the position of the third

#### Scenario: Position of the last event deleted
- **WHEN** the first 2 of an organisation's 3 events are deleted, and a client reads after the position of the second
- **THEN** the read returns the third event

### Requirement: Positions reveal no other organisation's activity
A position SHALL be opaque, and nothing in the positions an organisation's clients receive SHALL show how many events other organisations recorded.

#### Scenario: Busy neighbour
- **WHEN** one organisation records 2 events while another records 10,000 between them
- **THEN** the two positions the first organisation reads do not differ by a number from which 10,000 can be computed

#### Scenario: Position of another organisation
- **WHEN** a client reads events after a position issued to another organisation
- **THEN** the assessment platform refuses with 422, naming `after`

### Requirement: Events of a restored backup
After the database of the assessment platform is restored from a backup, on another database server too, its events SHALL keep their positions, and every event recorded after the restoration SHALL follow them, so that a client goes on reading from the position it stored.

#### Scenario: Backup restored on another server
- **WHEN** a client has read the events of an organisation, and the database is backed up, restored on a database server that has run fewer transactions, and served
- **THEN** the client reads the same events, and, after the last of them, the event of a change made since
