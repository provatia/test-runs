# kernel/events Specification

## Purpose

Defines the ordered log of events through which clients learn what changed in the kernel.

## Requirements

### Requirement: Event log
The kernel SHALL record an immutable event for every change of state that has an event type, carrying its type, time, actor (an API credential, named by its identifier; the candidate; or the kernel), the resource's state and, if it has one, identifier, and whether it concerns a preview attempt. The `result.created` and `result.finalized` events of a completed attempt SHALL follow its `attempt.completed` event, which SHALL give the reason that the candidate's state gives for the end.

#### Scenario: Attempt completes
- **WHEN** a fully machine-scored attempt is completed
- **THEN** the log gains `attempt.completed`, `result.created`, and `result.finalized` events for it, in that order

#### Scenario: Completion by time limit
- **WHEN** an attempt is completed because its time limit elapsed
- **THEN** the `attempt.completed` event names the kernel as its actor

#### Scenario: Termination by a client
- **WHEN** a client terminates an attempt
- **THEN** the `attempt.completed` event names the API credential that terminated it

#### Scenario: Completion by the candidate
- **WHEN** a candidate ends an attempt
- **THEN** the `attempt.completed` event names the candidate as its actor and carries no candidate identifier

#### Scenario: What ended an attempt
- **WHEN** attempts are completed by their candidate, by a client, by their time, and with their delivery
- **THEN** the `attempt.completed` events give the reasons `ended`, `terminated`, `time_limit_elapsed`, and `delivery_ended`

#### Scenario: Preview attempt completes
- **WHEN** a preview attempt is completed
- **THEN** its `attempt.completed`, `result.created`, and `result.finalized` events each state that they concern a preview attempt

### Requirement: Event types
The event types SHALL be `delivery.created`, `delivery.updated`, `delivery.closed`, `delivery.rescored`, `delivery.deleted`, `delivery.removed`, `attempt.started`, `attempt.suspended`, `attempt.resumed`, `attempt.completed`, `candidate.erased`, `candidate.removed`, `result.created`, `result.revised`, `result.finalized`, and `outage.ended`, each recorded by the operation its name describes, `delivery.rescored` when a rescoring ends.

#### Scenario: Delivery updated
- **WHEN** a delivery's review policy or title is changed
- **THEN** one `delivery.updated` event is recorded

#### Scenario: Delivery created, closed, and deleted
- **WHEN** a delivery is created, closed, and deleted
- **THEN** the log holds one `delivery.created`, one `delivery.closed`, one `delivery.deleted`, and, once its data is removed, one `delivery.removed` event for it, and no other event about it

### Requirement: Events and state change together
An event SHALL be recorded if and only if the state change it describes took effect.

#### Scenario: Failed operation
- **WHEN** a client starts an attempt in a closed delivery and the kernel refuses
- **THEN** no `attempt.started` event is recorded

### Requirement: Event contents
An event SHALL identify resources and their state and SHALL NOT contain a candidate identifier, candidate responses, candidate files, comments, or PNP documents. The erasure or deletion of the resources an event identifies SHALL leave the event as it is. A `candidate.erased` and a `candidate.removed` event SHALL identify the erasure and the erased attempts.

#### Scenario: Result event
- **WHEN** a `result.created` event is retrieved
- **THEN** it identifies the result and the attempt and contains neither response values nor the candidate identifier

#### Scenario: After erasure
- **WHEN** a candidate is erased
- **THEN** earlier events about their attempts remain, and the attempts they identify are no longer retrievable

#### Scenario: Erasure event
- **WHEN** a candidate with two attempts is erased
- **THEN** the `candidate.erased` event lists the identifiers of the two attempts and not the candidate identifier

### Requirement: Ordered retrieval
The kernel SHALL return a tenant's events in recorded order, after a position the client supplies or from the first event kept, filterable by event type. A read SHALL return at most its `limit` of events (`specs/services/api-conventions` "Page size") and the position to read after next: that of the last event returned when it returns its `limit`, and otherwise that of the last event it examined, of any type.

#### Scenario: Catching up after downtime
- **WHEN** 4 events were recorded after the position of the last event a client processed, and the client reads after that position with a `limit` of 3 and then after the position the answer returns
- **THEN** the first read returns the next 3 events in order with the position of the third, and the second the remaining one

#### Scenario: Filtered read past other events
- **WHEN** 5 events of other types were recorded after a position, and a client reads after it the events of the type `attempt.completed`
- **THEN** the read returns no events and a position after which a read of every type returns none of the 5

#### Scenario: Reading from the beginning
- **WHEN** a client reads a tenant's events without a position and with a `limit` of 3
- **THEN** the kernel returns the first 3 events of the tenant that it keeps, in order

### Requirement: Page of long events
A read SHALL end with the event that brings the states of its events to 512 KiB, as the database writes them, and SHALL then answer as one that returns its `limit`. A page SHALL hold one event at least, whatever its length, such as the erasure of a candidate with tens of thousands of attempts.

#### Scenario: Three long events
- **WHEN** three events whose states take 300 KiB each and one of 2 MiB are recorded after a position, and a client reads after it, and then after the position of each answer
- **THEN** the first read returns two of them, the second the third and the one of 2 MiB, and a third read answers with the position it was given

### Requirement: Events of some types in a long log
A read filtered by type SHALL examine at most the first 10,000 visible events after its position, so that its work does not grow with the log. One that waits SHALL go on, 10,000 at a time, until it finds an event of its types or has examined the last visible one. The position that a read was given, answered again, SHALL mean that no visible event follows it.

#### Scenario: Filtered read of a long log
- **WHEN** 10,005 events of other types and then an `attempt.completed` were recorded after a position, and a client reads after it the events of the type `attempt.completed`, and then after the position the answer returns
- **THEN** the first read returns no events and the position of the 10,000th, the second returns the `attempt.completed`, and a third read, after the position of the second, answers with that same position

#### Scenario: Event far behind others
- **WHEN** 10,005 events of other types and then an `attempt.completed` were recorded after a position, and a client waits 55 seconds after it for the events of the type `attempt.completed`
- **THEN** the one request returns the `attempt.completed` before its wait elapses

### Requirement: Repeatable reads
Reads of the event log from one position SHALL yield the same events in the same order, none omitted, or be refused as "Events kept for 90 days" states.

#### Scenario: Reading twice
- **WHEN** a client reads the events after a position twice
- **THEN** the events common to both readings are identical and in the same order

### Requirement: Positions reveal no other tenant's activity
A position SHALL reveal nothing of the events or transactions of other tenants, alone or compared with the tenant's other positions.

#### Scenario: Another tenant's events between two events
- **WHEN** tenant B records five events between two events of tenant A
- **THEN** neither the positions of A's two events nor their difference counts B's events or transactions

### Requirement: Waiting for events
A request for events after a position SHALL, when the client asks to wait and no later event exists, remain open until an event is recorded, and then return it, or until the requested wait elapses; `specs/kernel/performance` "Waiting event reads are answered promptly" bounds how soon it returns. The kernel SHALL refuse a wait longer than the longest wait `specs/kernel/candidate-session` "Longest wait" allows a candidate.

#### Scenario: Event arrives during the wait
- **WHEN** a client waits for events after the latest position and an attempt is completed meanwhile
- **THEN** the request returns the new events before its wait elapses

#### Scenario: Nothing happens
- **WHEN** a client waits 55 seconds and no event is recorded
- **THEN** the request returns an empty list and the same position when they have passed

#### Scenario: Wait longer than allowed
- **WHEN** a client requests events with a wait of 56 seconds
- **THEN** the kernel refuses the request

### Requirement: Events kept for 90 days
The kernel SHALL keep an event for 90 days after it was recorded, and then delete it, the earliest of a tenant first. It SHALL refuse a read after a position that a deleted event follows with 410 and the code `position_expired`, returning no event, and SHALL give in the refusal the position of the last visible event, so that a client that then reads the resources again, and the events after that position, misses no change.

#### Scenario: Position before the events kept
- **WHEN** the first 2 of a tenant's 3 events are deleted, and a client reads after the position of the first
- **THEN** the kernel refuses with 410 and `position_expired`, and the refusal gives the position of the third

#### Scenario: Position of the last event deleted
- **WHEN** the first 2 of a tenant's 3 events are deleted, and a client reads after the position of the second
- **THEN** the read returns the third event

#### Scenario: Event log read from its first event kept
- **WHEN** the first 2 of a tenant's 3 events are deleted, and a client reads without a position
- **THEN** the read returns the third event

### Requirement: Order of events recorded at once
The kernel SHALL return an event once the change that recorded it and every change that recorded an event before it have taken effect or failed, so that an event a client has not read never appears before one it has, and whatever other transaction is open on the database server.

#### Scenario: Earlier event committed later
- **WHEN** one change records an event and stays uncommitted while an attempt is completed, and a client waits for the events after the latest position
- **THEN** the read returns nothing until the first change is committed, and then its event before those of the completion

#### Scenario: Transaction of another application open
- **WHEN** a transaction that has written in the kernel's database and one that has written in another database of the server are open, and an attempt is completed
- **THEN** a client's read returns the events of the completion while both stay open
