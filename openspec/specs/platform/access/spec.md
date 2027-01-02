# platform/access Specification

## Purpose

Defines who may act on what in the assessment platform: the scopes, the six roles of staff members, platform credentials, and what only an administrator may do.

## Requirements

### Requirement: Scopes
Every operation on an organisation's data, except those of "Administration of staff and platform credentials", "A staff member's own operations", and the public endpoints of `specs/platform/api-conventions`, SHALL require a scope that this spec names for it, and reading the answers of a result those of `specs/platform/results` "Answers of a result". The assessment platform SHALL refuse with 403, naming the scope required, a request whose staff session or platform credential lacks it.

#### Scenario: Missing scope
- **WHEN** a platform credential with only `results:read` lists candidate records
- **THEN** the assessment platform refuses with 403 and names `candidates:read`

#### Scenario: Marker reading a recorded answer
- **WHEN** a staff member holding only the marker role takes a response whose file is a recording, and plays it
- **THEN** the taken response gives the file under `marks:write`, with no other scope

#### Scenario: Score board without a scope
- **WHEN** a person who has not signed in reads the score board of an examination while it is on
- **THEN** the board is returned

### Requirement: Read scopes of content, candidates, and examinations
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `content:read` | Reading, listing, exporting, and previewing content |
| `candidates:read` | Reading and listing candidate records and groups |
| `examinations:read` | Reading and listing examinations and their entries |
| `invigilation:read` | Observing the attempts of an examination, and reading its start code, its incidents, the record of an entry, and its report |

#### Scenario: Record of an entry
- **WHEN** a platform credential with only `examinations:read` requests the record of an entry
- **THEN** the assessment platform refuses with 403 and names `invigilation:read`

### Requirement: Read scopes of marks, results, and records
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `marks:read` | Reading the marks of an examination with their markers |
| `results:read` | Reading and exporting results |
| `events:read` | Reading the event log |
| `audit:read` | Reading the audit trail |

#### Scenario: Audit trail with the events scope
- **WHEN** a platform credential with only `events:read` lists audit records
- **THEN** the assessment platform refuses with 403 and names `audit:read`

### Requirement: Write scopes of content, candidates, and examinations
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `content:write` | Importing, writing, classifying, assembling, and deleting content, with its files |
| `candidates:write` | Creating, changing, and importing candidate records, and creating, changing, and deleting groups |
| `examinations:write` | Creating, changing, publishing, and closing examinations, deleting draft ones, and listing tests |

#### Scenario: Question written with a read scope
- **WHEN** a platform credential with only `content:read` creates a question
- **THEN** the assessment platform refuses with 403 and names `content:write`

### Requirement: Write scope of entries
`entries:write` SHALL authorise creating, changing, moving, withdrawing, reinstating, and deleting entries, and disclosing and replacing access codes, so that whoever enters candidates from another system can change no examination. A move of an entry whose attempt is open, which ends the attempt, SHALL need `invigilation:write` besides, and a withdrawal or a reinstatement after the close `results:release` instead (`specs/platform/entries` "Withdrawal after the close").

#### Scenario: Access codes with a read scope
- **WHEN** a platform credential with only `examinations:read` reads the access codes of an examination
- **THEN** the assessment platform refuses with 403 and names `entries:write`

#### Scenario: Credential of a shop
- **WHEN** a platform credential with `candidates:read`, `candidates:write`, `examinations:read`, and `entries:write` enters a buyer in a published examination, reads their link, withdraws them, and then closes the examination
- **THEN** the first three are accepted, and the fourth is refused with 403 and names `examinations:write`

#### Scenario: Move that ends an attempt
- **WHEN** a platform credential with `entries:write`, and then one with `invigilation:write` too, moves an entry whose attempt is open to another examination
- **THEN** the first is refused with 403, names `invigilation:write`, and leaves the attempt open, and the second is accepted

### Requirement: Write scopes of the conduct of an examination
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `admission:write` | Admitting and refusing waiting entries, and seeing their photos |
| `invigilation:write` | Suspending, resuming, granting time, terminating, recording incidents, reading the quit password of Safe Exam Browser, and signing reports |
| `marks:write` | Reading what there is to mark and one's own marks, taking, reading, and returning responses, and recording and changing marks |

#### Scenario: Marking with the invigilation scope
- **WHEN** a platform credential with only `invigilation:write` takes a response to mark
- **THEN** the assessment platform refuses with 403 and names `marks:write`

### Requirement: Write scope of coordination
The scope `coordination:write` SHALL authorise releasing an examination's start code.

#### Scenario: Start code released by an invigilator
- **WHEN** a staff member holding only the invigilator role releases the start code of an examination
- **THEN** the assessment platform refuses with 403 and names `coordination:write`

### Requirement: Write scopes of results and records
Each scope SHALL authorise:

| Scope | Operations |
|---|---|
| `results:release` | Releasing or holding back results, lifting terminations, switching score boards, setting `candidates_may_cancel` or `score_reports` to true, or, beyond a practice examination, `results_released` or `solutions_shown` to `at_completion` |
| `results:write` | Correcting scores, giving outcomes, rescoring, computing cohort scores |
| `records:delete` | Erasing candidate records, deleting closed examinations |

#### Scenario: Releasing with a read scope
- **WHEN** a platform credential with only `results:read` releases the results of an examination
- **THEN** the assessment platform refuses with 403 and names `results:release`

#### Scenario: Score changed with the scope that releases
- **WHEN** a platform credential with `results:read` and `results:release` corrects a score, gives an outcome, rescores an examination, and has its cohort scores computed again, each in its own request
- **THEN** the assessment platform refuses each with 403 and names `results:write`

#### Scenario: Erasure by an invigilator
- **WHEN** a staff member holding only the invigilator role erases a candidate record
- **THEN** the assessment platform refuses with 403 and names `records:delete`

#### Scenario: Examination that is gone or published, asked to be deleted
- **WHEN** a platform credential with only `records:delete` deletes a closed examination, repeats the request, and asks for the deletion of a published one
- **THEN** the first is deleted, the repeat is refused with 404, and the last with 409 and the code `examination_published`

#### Scenario: Cancelling offered by an invigilator
- **WHEN** a staff member holding only the invigilator role creates an examination whose candidates may cancel a result
- **THEN** the assessment platform refuses with 403 and names `results:release`

#### Scenario: Score board turned on by an invigilator
- **WHEN** a staff member holding only the invigilator role turns on the score board of an examination
- **THEN** the assessment platform refuses with 403 and names `results:release`

### Requirement: Roles
A staff member's roles SHALL give these scopes:

| Role | Scopes |
|---|---|
| Administrator | All |
| Author | `content:read`, `content:write` |
| Invigilator | `candidates:read`, `candidates:write`, `examinations:read`, `examinations:write`, `entries:write`, `admission:write`, `invigilation:read`, `invigilation:write` |
| Coordinator | The invigilator's, and `coordination:write` |
| Marker | `marks:write` |
| Results | `examinations:read`, `marks:read`, `results:read`, `results:release` |

#### Scenario: Invigilator and the content
- **WHEN** a staff member holding only the invigilator role retrieves the XML of an item
- **THEN** the assessment platform refuses with 403 and names `content:read`

#### Scenario: Author and the results
- **WHEN** a staff member holding only the author role lists the results of an examination
- **THEN** the assessment platform refuses with 403 and names `results:read`

#### Scenario: Invigilator and the results
- **WHEN** a staff member holding only the invigilator role exports the results of an examination they admitted candidates to
- **THEN** the assessment platform refuses with 403 and names `results:read`

#### Scenario: Two roles
- **WHEN** a staff member holding the author and marker roles imports a package and then takes a response from a marking queue
- **THEN** both requests are accepted

#### Scenario: Coordinator of an examination
- **WHEN** a staff member holding only the coordinator role releases the start code of an examination, admits a waiting entry, and lists the results
- **THEN** the first two are accepted, and the third is refused with 403, naming `results:read`

#### Scenario: Results read and released, and not changed
- **WHEN** a staff member holding only the results role lists the examinations, reads the results of a closed one with the marks of an essay, releases them, and then corrects the score of the essay
- **THEN** the first three are accepted, and the fourth is refused with 403, naming `results:write`

### Requirement: Reading the tests
Listing and reading the tests of the item bank, with their outlines, SHALL require `examinations:write` or `content:read`, either of which this spec names for it, and a refusal SHALL name `examinations:write`.

#### Scenario: Test read by its author
- **WHEN** a staff member holding only the author role assembles a test and reads the path its creation names in `Location`
- **THEN** the test is returned with its title, its version, and its outline, as the list of tests shows it to an invigilator

### Requirement: Tests named without their content
A request with `examinations:write` and without `content:read` SHALL list the tests, newest first, by identifier, title, and version, each with the identifier, label, base type, cardinality, and maximum of each test-level outcome, the QTI identifiers and titles of its parts and sections, its time limits and the longest an attempt runs, what it needs of each candidate, which device check fits it, and whether it shows solutions. It SHALL receive no item, and nothing else of a test's description.

#### Scenario: Invigilator choosing a test
- **WHEN** a staff member holding only the invigilator role lists the tests available for an examination
- **THEN** each test is returned with its identifier, title, and versions, the one created last first, and with no item reference

#### Scenario: Invigilator choosing the outcomes to rank by
- **WHEN** a staff member holding only the invigilator role lists the tests, one of which declares the test outcomes `SCORE`, `TWK`, `TIU`, and `TKP` in one test part of three sections
- **THEN** that test is returned with the four outcomes, the labels the test gives them, their base types and maxima, and the identifiers and titles of the part and the three sections, and with no item

#### Scenario: Invigilator reading how long tests last
- **WHEN** a staff member holding only the invigilator role lists a test of two parts of 30 and 45 minutes, and one in which its sections alone have a time limit
- **THEN** the first is returned with 4,500 seconds as the longest an attempt runs, and the second with no such time

### Requirement: Who made a test
Each test that the assessment platform returns SHALL say when it was made, and the name of the staff member who assembled it, where one did who is not removed, since two authors may give their tests one title.

#### Scenario: Two tests of one title
- **WHEN** two authors each assemble a test titled "Geography", and an invigilator lists the tests
- **THEN** each of the two is returned with the name of its author and when it was made

### Requirement: What a test needs of each candidate
A test SHALL need of each candidate each score that comes from elsewhere, by the identifier, label, type, and range it declares, and which of its chosen parts they take, each by its identifier, title, and the context variable that names it, and whether it has no other part. A score from elsewhere is a test outcome `externalMachine`, a single number, of a test without adaptive sections, that no cohort score targets. A chosen part's one condition asks if a context variable holds its identifier.

#### Scenario: Score of an earlier stage, and a part that some take
- **WHEN** an invigilator lists a test that declares the test outcome `SKD` `externalMachine`, "Nilai SKD", a float from 0 to 550, and whose part `PSI`, "Psikotes tambahan", is presented where `CHOSEN_PARTS` holds `PSI`
- **THEN** the test needs the score `SKD`, "Nilai SKD", a float from 0 to 550, and names the part `PSI`, "Psikotes tambahan", chosen by `CHOSEN_PARTS`, as one beside others

#### Scenario: Score that a cohort score of the template sets
- **WHEN** an invigilator lists a test made from a template whose cohort scores target every test outcome `externalMachine` of it
- **THEN** the test needs no score

#### Scenario: Needs of a later version
- **WHEN** a test needs nothing in version 1 and the score `SKD` in version 2, and an invigilator reads it as of version 1, and then without naming a version
- **THEN** the first answer names no score and the second `SKD`, and a request that names version 3 is refused with 404

### Requirement: Needs of the test an examination offers
An examination read alone SHALL say what the version of the test it offers needs of each candidate, without the scores that its own cohort scores target, to whoever may read the examination. It SHALL count the entries that are not withdrawn and hold no score, for each score needed, and those that take each number of chosen parts. Where the kernel has not described that version within 1 second, the answer SHALL leave this out and hold the rest, and the platform SHALL await it for the next.

#### Scenario: Examinations of two tests
- **WHEN** an invigilator reads an examination without cohort scores whose test declares `SKD` `externalMachine`, a single float, and another of that test with a cohort score that targets `SKD`
- **THEN** the first needs the score `SKD`, and the second none

#### Scenario: Who lacks a score, and who chose no part
- **WHEN** an invigilator reads an examination whose test needs `SKD` and lets each candidate choose among three parts, with 4 entries: one holds 398 and took two parts, one goes without a score and took one, one holds neither score nor choice, and one, withdrawn, holds nothing either
- **THEN** 1 entry lacks `SKD`, 1 entry takes 2 parts, 1 takes 1, and 1 takes none, of a test that has no part but the three

#### Scenario: Examination read while the kernel does not answer
- **WHEN** an invigilator reads an examination while the kernel accepts requests and answers none, and has not described its test since the platform started
- **THEN** the examination is returned 1 second later, and does not say what its test needs of each candidate

#### Scenario: Examination read again once the kernel has answered late
- **WHEN** an invigilator reads an examination, whose test the kernel describes only after the answer, and reads it again
- **THEN** the second answer says what its test needs of each candidate, and the kernel was asked for the description once

### Requirement: Cohort scores stated with the content
A request that states cohort scores (`specs/platform/cohort-scoring` "Cohort scoring settings"), which name items of the test, SHALL need `content:read` besides `examinations:write`.

#### Scenario: Cohort scores stated by an invigilator
- **WHEN** a staff member holding only the invigilator role states a cohort score for an examination
- **THEN** the assessment platform refuses with 403 and names `content:read`

### Requirement: Administration of staff and platform credentials
Only a staff session whose staff member holds the administrator role SHALL create, import, list, retrieve, change, deactivate, activate, or reset a staff member, remove the name of one, or issue, list, retrieve, or revoke a platform credential. A platform credential SHALL do none of these, whatever its scopes.

#### Scenario: Platform credential creating a staff member
- **WHEN** a platform credential carrying every scope creates a staff member, and imports a file of them
- **THEN** the assessment platform refuses each with 403 and the code `administrator_required`

#### Scenario: Invigilator lists staff members
- **WHEN** a staff member holding only the invigilator role lists the staff members of the organisation
- **THEN** the assessment platform refuses with 403 and the code `administrator_required`

### Requirement: A staff member's own operations
A staff session SHALL, whatever its roles, retrieve its own staff member with its roles and scopes, set its own locale to `en` or `id`, change its own password, confirm who its staff member is, and list and end their staff sessions, as `specs/platform/sign-in` states, and sign out. A platform credential SHALL perform none of these.

#### Scenario: Marker reads their own roles
- **WHEN** a staff member holding only the marker role retrieves their own staff member
- **THEN** the response holds the marker role, the scope `marks:write`, and their locale

#### Scenario: Marker sets a locale
- **WHEN** a staff member holding only the marker role sets their locale to `id`
- **THEN** their staff member is returned with the locale `id`

### Requirement: Platform credentials
An administrator SHALL be able to issue a platform credential with a name of 1 to 200 characters, a set of scopes, and an optional expiry. Its secret SHALL be disclosed in the response that issues it and in no other, and a request carrying it SHALL act within its organisation with its scopes.

#### Scenario: Platform credential for a proctoring service
- **WHEN** an administrator issues a platform credential named "Proctoring" with `examinations:read`, `admission:write`, `invigilation:read`, and `invigilation:write`
- **THEN** a request carrying its secret admits a waiting entry, and one that lists candidate records is refused, naming `candidates:read`

#### Scenario: Secret after issue
- **WHEN** an administrator retrieves a platform credential issued earlier
- **THEN** the response holds its name, scopes, and expiry, and no secret

### Requirement: Revoked and expired platform credentials
The assessment platform SHALL refuse as unauthenticated a request carrying a platform credential that an administrator has revoked or whose expiry has passed.

#### Scenario: Revoked platform credential
- **WHEN** an administrator revokes a platform credential and a client then lists examinations with it
- **THEN** the assessment platform refuses with 401

#### Scenario: Expired platform credential
- **WHEN** a client makes a request with a platform credential 1 second after its expiry
- **THEN** the assessment platform refuses with 401

### Requirement: Platform credential lifetime bound
The assessment platform SHALL refuse to issue a platform credential whose expiry is in the past, naming `expires_at`.

#### Scenario: Expiry in the past
- **WHEN** an administrator issues a platform credential on 2027-01-11 with the expiry 2027-01-10T00:00:00Z
- **THEN** the assessment platform refuses with 422 and names `expires_at`
