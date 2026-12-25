# lti/personal-data Specification

## Purpose

Defines what the LTI tool keeps of a person, and how it erases it with the kernel.

## Requirements

### Requirement: Minimal personal data
The tool SHALL store, about a learning platform user, only the issuer, the subject claim, and the identifiers needed to return scores, and SHALL NOT store names or email addresses. It SHALL keep a launched attempt, with its learner's subject claim, until the registration it was last launched through is removed, and any other that its scores go through, or the kernel erases the attempt's candidate, and the subject claim of a launch that recorded no attempt for about an hour.

#### Scenario: Launch cut off without an attempt
- **WHEN** a launch was cut off 61 minutes ago, and the kernel holds no attempt of its candidate in the delivery
- **THEN** the tool, once it runs, no longer holds the learner's subject claim

#### Scenario: Launch carrying a name and email
- **WHEN** a launch includes the user's name and email claims
- **THEN** neither is stored

### Requirement: Erasure of a candidate's attempts
In the transaction that stores the position past a `candidate.erased` event, the tool SHALL delete each attempt the event names, with its waiting score and the timestamps of the scores sent for it, whatever line items its launches declared, since `specs/kernel/attempts` "Completion of an erasure" leaves no row of the kernel holding the candidate. An event naming no attempt SHALL change nothing and SHALL NOT be logged as an `error`.

#### Scenario: Candidate erased
- **WHEN** the tool reads a `candidate.erased` event naming an attempt whose score waits for a retry and whose line item and user have a score timestamp
- **THEN** the tool's database no longer holds the attempt, its learner's subject claim, the waiting score, or the timestamp

#### Scenario: Candidate without attempts erased
- **WHEN** the tool reads a `candidate.erased` event whose `attempts` is empty
- **THEN** the tool deletes nothing and logs no `error`

### Requirement: Erasure around a launch
A launch SHALL record no attempt that the kernel erased while the launch was under way: when the tool has read an erasure since the launch began, the launch SHALL first ask the kernel whether it still holds the attempt, and for another when it does not. The erasure of one candidate SHALL lose no score of another's.

#### Scenario: Candidate erased while a launch is under way
- **WHEN** the tool reads the `candidate.erased` event of an attempt while the launch that started it still waits for the kernel's answer
- **THEN** the tool does not record the attempt erased, and the launch shows an attempt started anew

#### Scenario: Another candidate erased while a launch is under way
- **WHEN** the tool reads the `candidate.erased` event of another candidate before a launch's attempt is started, and the attempt is completed before the launch has recorded it
- **THEN** the learning platform receives one score of the attempt

### Requirement: Erasure during score publication
A score whose attempt is deleted while it is being published SHALL be neither given a timestamp nor sent.

#### Scenario: Candidate erased while a score is published
- **WHEN** one instance has claimed an attempt's score and fetched its result, and another instance then stores the position past the `candidate.erased` event naming the attempt
- **THEN** the score is not sent, and the tool's database holds no timestamp of the attempt's line item and user
