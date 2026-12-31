# platform/audit Specification

## Purpose

Defines the audit trail of an organisation: the record of who did what and when, which no operation of the assessment platform changes, so that the conduct of an examination can be reconstructed.

## Requirements

### Requirement: Audit records
The assessment platform SHALL record, for every request of a staff session, a platform credential, or the operator that changes an organisation's data, an audit record holding its time, its actor (a staff member, a platform credential, or the operator, each by identifier), the action, and the identifier of the resource it concerned.

#### Scenario: Admission by an invigilator
- **WHEN** the invigilator `stf_01` admits the entry `ent_07` at 2027-01-11T08:02:10Z
- **THEN** the audit trail holds a record with that time, the actor `stf_01`, the action `entry.admit`, and the resource `ent_07`

#### Scenario: Time granted by a platform credential
- **WHEN** a platform credential grants 10 minutes to an attempt
- **THEN** the audit record names the platform credential by its identifier and the action `attempt.grant_time`

#### Scenario: Report key replaced after a leak
- **WHEN** the operator rotates the report key of an organisation, and then revokes the one that leaked
- **THEN** the audit trail holds an `organization.rotate_report_key` and an `organization.revoke_report_key` of the operator, each with the organisation as its resource

### Requirement: Change and record together
An audit record SHALL exist whenever the change it describes took effect, and no audit record SHALL exist for a change that did not.

#### Scenario: Refused change
- **WHEN** a request to publish an examination is refused because its `closes_at` has passed
- **THEN** the audit trail holds no `examination.publish` record for it

#### Scenario: Failure while recording
- **WHEN** the database refuses the write of an audit record during a request that closes an examination
- **THEN** the examination is still published and the request is answered with an error

### Requirement: Imports, assemblies, and outcomes recorded first
The assessment platform SHALL record an import, an assembly, and an outcome staff give before asking the kernel, so that one whose answer is lost is in the audit trail within 3 minutes, with its actor and when it was asked, as `content.import_unconfirmed`, `content.assemble_unconfirmed`, or `outcome.supply_unconfirmed`, of the organisation, or of the test revised or the attempt's outcome. One whose outcome is learnt SHALL leave only that record; one known not to be carried out SHALL leave none.

#### Scenario: Import whose outcome is not known
- **WHEN** the author `stf_02` imports a package at 2027-01-11T08:02:10Z, and the assessment platform's database fails once the kernel has the package
- **THEN** the audit trail holds, within 3 minutes, a record with that time, the actor `stf_02`, and the action `content.import_unconfirmed`

#### Scenario: Import repeated until it is recorded
- **WHEN** the import of a package fails likewise and its client repeats it with the same `Idempotency-Key` within a minute, which succeeds
- **THEN** the audit trail gains one record for both, of the action `content.import`

#### Scenario: Outcome whose answer was lost
- **WHEN** an administrator gives the outcome `THETA` of an attempt, and the assessment platform's database fails once the kernel has taken it
- **THEN** the audit trail holds, within 3 minutes, a record of `THETA` of the attempt with the administrator and the action `outcome.supply_unconfirmed`, and the cohort scores of the closed examination are computed again

### Requirement: Questions recorded
The assessment platform SHALL record each version of a question, a passage, or a question set it stores as `content.write`, of that version, and each change of a topic as `content.classify`, of that item. A write whose outcome it does not learn SHALL be in the audit trail within 3 minutes as `content.write_unconfirmed`, with its actor and the time it was asked, of the content a new version was asked for, otherwise of the organisation. An uploaded file SHALL leave no record.

#### Scenario: Question written and corrected
- **WHEN** the author `stf_02` creates a question and the author `stf_03` stores a second version of it
- **THEN** the audit trail holds two records of the action `content.write`, the first naming `stf_02` and version 1, the second `stf_03` and version 2, and neither holds a word of the question

#### Scenario: Question whose outcome is not known
- **WHEN** the author `stf_02` creates a question at 2027-01-11T08:02:10Z, and the assessment platform's database fails once the kernel has the question
- **THEN** the audit trail holds, within 3 minutes, a record with that time, the actor `stf_02`, and the action `content.write_unconfirmed`

### Requirement: Sign-ins recorded
The assessment platform SHALL record every successful sign-in, every failed sign-in for an email address of a staff member, and every request to change one's own password with a wrong password or code, as a failed sign-in, each with its time and its actor. Sign-ins refused while `specs/platform/sign-in` "Failed sign-ins" refuses them SHALL leave one record for each period of refusal.

#### Scenario: Failed sign-in
- **WHEN** a sign-in for `ani@example.org` fails
- **THEN** the audit trail of Ani's organisation holds a `staff.sign_in_failed` record naming Ani's identifier

#### Scenario: Sign-ins during a refusal
- **WHEN** 500 sign-ins for `ani@example.org` are made during the 15 minutes in which Ani's sign-ins are refused
- **THEN** the audit trail gains one `staff.sign_in_refused` record for those 15 minutes

### Requirement: Refusals for a missing scope recorded
The assessment platform SHALL record a request refused for a missing scope as `access.refused`, with its time, its actor, and the scope. One record SHALL stand for that actor's refusals for that scope for an hour, but refusals at once MAY each leave one.

#### Scenario: Refused for a missing scope
- **WHEN** a marker requests the results of an examination, again 20 minutes later, and once more after 2 hours
- **THEN** the audit trail holds two `access.refused` records, each naming the marker and the scope `results:read`

### Requirement: Disclosures recorded
The assessment platform SHALL record every export of results or of what is held about a candidate, disclosure of access codes or of a quit password (`specs/platform/safe-exam-browser` "Reading the quit password"), return of a candidate's photo, for each entry whose photo it returns, and export of a content package, with its actor and the resource exported. The record SHALL be written before the first of what it discloses is sent, so that an export that ends early is recorded as it was asked for.

#### Scenario: Access codes disclosed
- **WHEN** an invigilator reads the access codes of an examination
- **THEN** the audit trail holds an `examination.disclose_access_codes` record naming the invigilator and the examination

#### Scenario: Quit password disclosed
- **WHEN** an invigilator reads the quit password of an examination twice
- **THEN** the audit trail holds two `examination.disclose_quit_password` records, each naming the invigilator and the examination

#### Scenario: Photo returned to an administrator
- **WHEN** an administrator asks during the window for the photo of the entry `ent_07`, and prints the slips with photos of a room of 20 entries
- **THEN** the audit trail holds an `entry.view_photo` record naming the administrator and `ent_07`, and one for each of the 20 entries

#### Scenario: Results exported
- **WHEN** an administrator exports the results of an examination
- **THEN** the audit trail holds an `examination.export_results` record naming the administrator and the examination

#### Scenario: Copy for a candidate
- **WHEN** an administrator exports what is held about the candidate record `cnd_01`
- **THEN** the audit trail holds a `candidate.export` record naming the administrator and `cnd_01`

#### Scenario: Content package exported
- **WHEN** an author exports version 1 of a test
- **THEN** the audit trail holds a `content.export` record naming the author and the test version

#### Scenario: Export that ends early
- **WHEN** an author exports version 1 of a test, and the kernel breaks the package off half-way
- **THEN** the audit trail holds a `content.export` record naming the author and the test version

### Requirement: Reading of questions recorded
Before it answers with a version of a question and its key, or of a passage, the assessment platform SHALL record its actor and that version as `content.read`: for its document, an item of a result, a response to mark, or a stored version previewed; for the answers of a result and the questions whose keys are to be checked, the version of the test. One record SHALL stand for both for an hour, but readings at once MAY each leave one. A title, a file, and the author's own write SHALL leave none.

#### Scenario: Question opened
- **WHEN** the author `stf_02` opens version 3 of a question that `stf_03` wrote, again 20 minutes later, and once more after 2 hours
- **THEN** the audit trail holds two `content.read` records, each naming `stf_02` and version 3 of the question

#### Scenario: Titles listed
- **WHEN** an author lists the item bank, opens the page of a test, and asks for a version of a question that the item bank does not hold
- **THEN** the audit trail holds no `content.read` record

#### Scenario: Document of a question asked for as a file
- **WHEN** an author asks for the file at the path at which the document of a question is stored
- **THEN** the assessment platform answers 404, as for a path that holds no file

#### Scenario: Question read in a result
- **WHEN** an administrator reads an item of the result of an attempt that was given version 1 of its question, and rescored with version 2
- **THEN** the audit trail holds a `content.read` record naming the administrator and version 1 of the question

#### Scenario: Answers of a result read
- **WHEN** a staff member holding only the results role reads the results of two attempts of version 1 of a test within an hour, once their examination is closed, and opens one question of the first
- **THEN** the audit trail holds two `content.read` records of them, one naming version 1 of the test and one the version of the question

#### Scenario: Right options read before a release
- **WHEN** an administrator reads twice within an hour the questions of an examination whose keys are to be checked, which name the right option of one, and a staff member holding only the results role reads them before the close and after it
- **THEN** the audit trail holds two `content.read` records of them, one naming the administrator and one, of the reading after the close, the staff member, each with the version of the test the examination offers

#### Scenario: Responses taken to mark
- **WHEN** a marker takes three responses to one question within an hour, and reads the last again
- **THEN** the audit trail holds one `content.read` record naming the marker and the version that the candidates were given

#### Scenario: Preview started
- **WHEN** an author starts a preview of version 1 of a test, and one of a question that is not stored
- **THEN** the audit trail holds one `content.read` record, which names version 1 of the test

### Requirement: Retentions recorded
The assessment platform SHALL record a change of the retention of closed examinations as `organization.set_examination_retention`, and one of photos as `organization.set_photo_retention`. An examination deleted because its retention has passed SHALL be recorded as `examination.expire`, and each candidate record erased with it as `candidate.expire`, with the administrator who had last changed the retention as the actor.

#### Scenario: Examination deleted by its retention
- **WHEN** the retention that the administrator `stf_01` gave passes for an examination with 2 entries, whose candidate records have no other entry and no group
- **THEN** the audit trail holds an `organization.set_examination_retention`, an `examination.expire` of the examination, and a `candidate.expire` of each candidate record, all of `stf_01`, and no `examination.delete`

### Requirement: Audit records hold no secret and no name
An audit record SHALL hold identifiers and SHALL hold no candidate's name or reference, no access code, no password, link, or one-time password, no mark's value, and no content.

#### Scenario: Candidate record created
- **WHEN** an invigilator creates a candidate record named "Budi Santoso"
- **THEN** the audit record holds the candidate record's identifier and not the text "Budi Santoso"

### Requirement: Audit trail is unalterable
The assessment platform's API and commands SHALL offer no operation that changes or deletes an audit record, and audit records SHALL remain when the staff member, platform credential, or resource they name is deactivated, revoked, or deleted. They SHALL be removed only with their organisation.

#### Scenario: Deleted examination
- **WHEN** an administrator deletes a closed examination
- **THEN** the audit records of its publication, admissions, and release are still returned

### Requirement: Reading the audit trail
The assessment platform SHALL return to a request with `audit:read` an organisation's audit records in the order they were recorded, filterable by actor, by action, by resource, and by a range of time.

#### Scenario: Actions of one staff member on one day
- **WHEN** an administrator lists the audit records of the actor `stf_01` from 2027-01-11T00:00:00Z to 2027-01-12T00:00:00Z
- **THEN** only the records of `stf_01` within that range are returned, earliest first
