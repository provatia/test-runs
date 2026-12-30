# lti/personal-data Specification

## Purpose

Defines what the LTI tool keeps of a person, how an operator takes it out, and how the tool erases it with the kernel.

## Requirements

### Requirement: Minimal personal data
The tool SHALL store, about a learning platform user, only the issuer, the subject claim, and the identifiers needed to return scores, and SHALL NOT store names or email addresses. It SHALL keep a launched attempt, with its learner's subject claim, until the registration it was last launched through is removed, and any other that its scores go through, or the kernel erases its candidate or deletes its delivery, and the subject claim of a launch that recorded no attempt for about an hour.

#### Scenario: Launch cut off without an attempt
- **WHEN** a launch was cut off 61 minutes ago, and the kernel holds no attempt of its candidate in the delivery
- **THEN** the tool, once it runs, no longer holds the learner's subject claim

#### Scenario: Launch carrying a name and email
- **WHEN** a launch includes the user's name and email claims
- **THEN** neither is stored

### Requirement: Export of a registration
A command SHALL print what the tool holds through one registration, and nothing that belongs to another alone, for an operator to enter a refused score by hand, erase a learner, and give a customer who leaves what is theirs: a JSON object on a line for each link, with its delivery and attempt limit, and for each attempt launched last through the registration or whose scores go through it, with its learner's subject claim and candidate in the kernel, and the line items of those scores.

#### Scenario: Learner of a score that was refused
- **WHEN** a learning platform refuses the score of an attempt, and the operator exports the registration that the log record of it names
- **THEN** the export names the attempt of the record, with its learner's subject claim and its line item

#### Scenario: Learning platform that leaves
- **WHEN** an operator exports a registration with 1,400 links and 1,400 attempts, one of them launched last through another registration of its issuer, which has a link and an attempt of its own too
- **THEN** the command prints each of the 2,800 once, and neither the link nor the attempt of the other

#### Scenario: Learner who asks to be erased
- **WHEN** two learners have completed an attempt each, and the operator erases with the kernel the candidate that an export gives for the first
- **THEN** the next export holds the attempt of the second alone

### Requirement: Attempts erased or deleted
In the transaction that stores the position past a `candidate.erased` or a `delivery.deleted` event, the tool SHALL delete each attempt that the erasure names, or that is of the delivery, with its waiting score and the timestamps of the scores sent for it, whatever line items its launches declared: the kernel keeps neither, and no later erasure names an attempt of a deleted delivery. An erasure naming no attempt SHALL change nothing and SHALL NOT be logged as an `error`.

#### Scenario: Candidate erased
- **WHEN** the tool reads a `candidate.erased` event naming an attempt whose score waits for a retry and whose line item and user have a score timestamp
- **THEN** the tool's database no longer holds the attempt, its learner's subject claim, the waiting score, or the timestamp

#### Scenario: Candidate without attempts erased
- **WHEN** the tool reads a `candidate.erased` event whose `attempts` is empty
- **THEN** the tool deletes nothing and logs no `error`

#### Scenario: Delivery deleted
- **WHEN** the tool reads the `delivery.deleted` event of a delivery with an attempt whose score waits for a retry and whose line item and user have a score timestamp, and holds the same of an attempt of another delivery
- **THEN** the tool's database holds nothing of the first attempt and its learner, and all of the other

### Requirement: Attempts erased or deleted around a launch
A launch SHALL record no attempt that the kernel erased, or deleted with its delivery, while the launch was under way: when the tool has read of either since the launch began, the launch SHALL first ask the kernel whether it still holds the attempt, and for another when it does not, and SHALL leave nothing when that is refused. The erasure of one candidate SHALL lose no score of another's.

#### Scenario: Candidate erased while a launch is under way
- **WHEN** the tool reads the `candidate.erased` event of an attempt while the launch that started it still waits for the kernel's answer
- **THEN** the tool does not record the attempt erased, and the launch shows an attempt started anew

#### Scenario: Delivery deleted while a launch is under way
- **WHEN** a learner launches the link of their open attempt again, and the attempt ends and the tool reads the `delivery.deleted` event of its delivery after the kernel has told the launch of the attempt, and before the launch has recorded it
- **THEN** the launch is refused with 404, and the tool's database holds nothing of the learner

#### Scenario: Another candidate erased while a launch is under way
- **WHEN** the tool reads the `candidate.erased` event of another candidate before a launch's attempt is started, and the attempt is completed before the launch has recorded it
- **THEN** the learning platform receives one score of the attempt

### Requirement: Erasure during score publication
A score whose attempt is deleted while it is being published SHALL be neither given a timestamp nor sent.

#### Scenario: Candidate erased while a score is published
- **WHEN** one instance has claimed an attempt's score and fetched its result, and another instance then stores the position past the `candidate.erased` event naming the attempt
- **THEN** the score is not sent, and the tool's database holds no timestamp of the attempt's line item and user
