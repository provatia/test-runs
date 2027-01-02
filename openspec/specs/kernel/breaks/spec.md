# kernel/breaks Specification

## Purpose

Defines the breaks a candidate takes from an attempt by themselves: who may, how long, what a break stops, and what ends it.

## Requirements

### Requirement: Break of a candidate
The kernel SHALL suspend an attempt in progress with the reason `break` at the request of its candidate, where the attempt's PNP document gives `breaks` as true. Such a break is a suspension as `specs/kernel/attempts` "Suspending and resuming" states it: every response recorded stays, and the kernel gives the candidate no item.

#### Scenario: Break and return
- **WHEN** a candidate whose PNP document gives `breaks` as true, with 20 minutes left in the test and 3 responses recorded, takes a break for 5 minutes and returns
- **THEN** the attempt is `suspended` with the `suspension_reason` `break`, and then in progress at the same item, with 20 minutes left, the 3 responses, and the number of attempts at each item as before

#### Scenario: Item requested during a break
- **WHEN** a candidate on a break retrieves the item
- **THEN** the kernel refuses with 409 and the code `attempt_suspended`

#### Scenario: Break while a stage is awaited
- **WHEN** a candidate takes a break while the attempt awaits a stage of an adaptive section, the stage arrives, and the candidate returns
- **THEN** the candidate continues at the first item of the stage, and the CAT engine has received no request that tells of the break

### Requirement: Break not granted
The kernel SHALL refuse, with 403 and the code `breaks_not_granted`, a break in an attempt that "Break of a candidate" gives none, and the attempt SHALL stay in progress.

#### Scenario: PNP document without breaks
- **WHEN** the candidates of an attempt with no PNP document and of one whose document gives `breaks` as false each ask for a break
- **THEN** each is refused with 403 and the code `breaks_not_granted`, and its time runs on

### Requirement: Breaks told to the candidate
Every state of an open attempt that the kernel returns to a candidate who is granted breaks SHALL say so, with the seconds of breaks left where the delivery limits them and the identifier of the break the candidate is on, and SHALL say nothing of breaks to another candidate.

#### Scenario: Time of breaks left
- **WHEN** a candidate has taken 4 minutes of breaks in an attempt whose delivery states `break_seconds` 600, and reads the attempt's state
- **THEN** the state carries 360 seconds of breaks left

#### Scenario: Candidate without breaks
- **WHEN** a candidate whose attempt has no PNP document reads its state
- **THEN** the state has no member that names breaks

### Requirement: Returning from a break
The kernel SHALL resume an attempt suspended for a break at the request of its candidate that names this break, with any candidate session token valid for the attempt, and SHALL refuse with 409 and the code `attempt_suspended` a candidate's return to an attempt suspended for another reason or by a client.

#### Scenario: Return in another browser
- **WHEN** a candidate starts a break, closes the browser, and returns with a new candidate session token
- **THEN** the attempt is in progress at the item it was at

#### Scenario: Return that arrives late
- **WHEN** a candidate has returned from a break and taken another, and a copy of the first return arrives
- **THEN** it is answered with the attempt on the second break, which goes on

#### Scenario: Suspended by a client
- **WHEN** a client has suspended an attempt whose candidate is granted breaks, and the candidate asks to return
- **THEN** the kernel refuses with 409 and the code `attempt_suspended`, and the attempt stays suspended

### Requirement: Limit of breaks
In a delivery that states `break_seconds`, the kernel SHALL resume an attempt on a break within 10 seconds of the moment its breaks add up to that time, whether or not the candidate is connected, and SHALL refuse a further break with 409 and the code `breaks_used_up`. The attempt's time SHALL run from that moment, or from the end of the outage it falls within (`specs/kernel/outages`).

#### Scenario: Limit reached while away
- **WHEN** a candidate with 20 minutes left takes a break in an attempt that has 60 seconds of breaks left, closes the browser, and returns 3 minutes later
- **THEN** the attempt is in progress with 18 minutes left, and a further break is refused with 409 and the code `breaks_used_up`

#### Scenario: Sum of several breaks
- **WHEN** a delivery states `break_seconds` 600, and a candidate takes breaks of 4 and 5 minutes
- **THEN** both are allowed, and a third ends after 60 seconds

#### Scenario: File read after the limit
- **WHEN** a candidate downloads a file they uploaded in an attempt whose break reached its limit 1 second before
- **THEN** the kernel returns the file, as of an attempt in progress

### Requirement: Break and a client's intervention
A client's resumption SHALL end a break. A client's suspension of an attempt on a break SHALL take the break over and leave the attempt suspended by the client, the time from then on counting as no break; the attempt SHALL say so until a resumption, which ends that break too, except as "Break given back after a suspension" states. A termination SHALL complete the attempt with the responses recorded.

#### Scenario: Suspended during a break
- **WHEN** a client suspends an attempt 2 minutes into a break, resumes it 10 minutes later, and the delivery states `break_seconds` 600
- **THEN** the candidate cannot return in between, and then has 480 seconds of breaks left

#### Scenario: Break ended by a client
- **WHEN** a client resumes an attempt on a break
- **THEN** the attempt is in progress, and its time runs

### Requirement: Break given back after a suspension
A client's resumption MAY say that the break goes on. It SHALL then give back a break that a suspension took over, with the time of breaks that was left at the suspension, until the candidate returns or the limit ends it; SHALL be refused with 409 and the code `attempt_not_suspended` for an attempt on a break; and SHALL resume any other.

#### Scenario: Break given back after a suspension
- **WHEN** a client suspends an attempt 2 minutes into a break, says 10 minutes later that the break goes on, and another request says so again, the delivery stating `break_seconds` 600
- **THEN** the candidate is on that break, with 480 seconds of breaks left and the time of the test they had when it started, and the second request is refused

#### Scenario: Break given back that reaches its limit
- **WHEN** the candidate does not return from a break given back with 480 seconds left
- **THEN** the attempt is in progress 480 seconds later, and its time runs from then on

#### Scenario: Break taken over and given back out of order
- **WHEN** a client asks for a suspension of an attempt on a break with the order 1, for a resumption that keeps the break with 2, and for a suspension with 4, and the kernel has the resumption before the first suspension, and the last before a resumption with the order 3
- **THEN** the first suspension and the last resumption are refused with `stale_order`, and the candidate is on the break, and then suspended by the client

#### Scenario: End of the delivery while a client holds a break
- **WHEN** a client suspends an attempt on a break, and the delivery ends before it resumes the attempt
- **THEN** the attempt is completed at that end

### Requirement: Break and the clocks
A break SHALL stop the time of every timed unit and move the close of a scheduled test part as any suspension does (`specs/kernel/candidate-session` "Kernel-enforced time" and "Test part closed later for lost or granted time"), and SHALL NOT move the delivery's `ends_at`, at which the attempt is completed.

#### Scenario: Section and test
- **WHEN** a candidate with 10 minutes left in a section and 40 in the test takes a break of 15 minutes
- **THEN** 10 and 40 minutes are left when they return

#### Scenario: End of the delivery during a break
- **WHEN** a delivery's `ends_at` is 12:30:00, and a candidate on a break since 12:20:00 has recorded 12 responses
- **THEN** the attempt is completed at 12:30:00 with the 12 responses, and the state read at 12:25:00 said that 300 seconds were left until the end

### Requirement: Break repeated or at once with another request
A request for a break SHALL carry an identifier. One repeated with it, one sent during a break, a return that names an earlier break, and a return to an attempt in progress SHALL change nothing and answer with the attempt's state. A save sent at the moment of a break SHALL be recorded, or refused with the code `attempt_suspended`.

#### Scenario: Break asked for twice
- **WHEN** a candidate's request for a break is sent again because its answer was lost
- **THEN** both are answered with the attempt on a break, and the trail holds one suspension

#### Scenario: Request that arrives after the return
- **WHEN** a copy of a candidate's request for a break arrives once they are back from it
- **THEN** it is answered with the attempt in progress, whose time runs on

#### Scenario: Request of another tab that arrives after the return
- **WHEN** a candidate on a break asks for one in a second tab, returns in the first, and a copy of the second tab's request arrives then
- **THEN** it is answered with the attempt in progress, whose time runs on

#### Scenario: Two tabs
- **WHEN** a candidate returns in two tabs at the same moment
- **THEN** the attempt is in progress, and the trail holds one resumption

### Requirement: Breaks recorded
The kernel SHALL record the start and the end of a break in the activity trail, and in the events `attempt.suspended` and `attempt.resumed`, with the reason `break` and what started or ended it as the actor: the candidate, a client, or the kernel at the limit. It SHALL record a break given back as another, which the client started. The result of an attempt SHALL NOT say that its candidate was granted or took a break, except by the PNP document it returns to a client.

#### Scenario: Break that reached its limit
- **WHEN** a candidate starts a break that the limit ends
- **THEN** the trail holds a suspension by the candidate at the item they were at and a resumption by the kernel, each with its time and the reason `break`

#### Scenario: Result after a break
- **WHEN** two candidates give the same responses in the same time, one of them with a break between
- **THEN** their scores, outcomes, and durations are equal, and the result of neither names a break
