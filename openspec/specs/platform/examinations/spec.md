# platform/examinations Specification

## Purpose

Defines an examination: one test version offered to a list of candidates within a window, its states from the draft through the publication to the close, what may still change in each, its deletion, and how staff find it. Its entries, how its attempts go, its admission, its release, and its scores have specs of their own.

## Requirements

### Requirement: Examination
An examination SHALL have a title of 1 to 200 characters, one test version of the item bank, the times of "Window", an attempt limit from 1 to 10, the marking settings of `specs/platform/marking` "Marking settings", and what a candidate reads with the access code after the release: `nothing`, `score`, `score_and_responses`, or `score_responses_and_solutions`. It SHALL be `nothing` unless the request states another.

#### Scenario: Examination created
- **WHEN** an invigilator creates an examination titled "Algebra 1, January" from version 2 of the test "Algebra 1", open from 2027-01-11T08:00:00Z to 2027-01-11T12:00:00Z, with an attempt limit of 1
- **THEN** the examination is returned in the state `draft` with those values, its candidates read `nothing` after the release, an invigilator admits its entries, its results are released by staff, and its score board is off

#### Scenario: Window that closes before it opens
- **WHEN** an invigilator creates an examination whose `closes_at` is 1 hour before its `opens_at`
- **THEN** the assessment platform refuses with 422, naming `closes_at`

### Requirement: Window
An examination SHALL state `opens_at`, before which no access code is accepted, `closes_at`, after which no attempt starts, and optionally `ends_at`, no earlier than `closes_at`, which is the `ends_at` of its delivery: the kernel completes every open attempt at it (`specs/kernel/deliveries` "End of a delivery"). An attempt open at `closes_at` SHALL continue until its own time ends, the candidate ends it, or `ends_at`.

#### Scenario: Additional time past the end of admission
- **WHEN** a candidate whose PNP document declares 15 additional minutes starts at 08:00 an attempt of a test with a maximum time of 240 minutes, in an examination whose `closes_at` is 12:00 and that states no `ends_at`
- **THEN** the attempt is in progress at 12:10 with 5 minutes remaining

#### Scenario: End before the end of admission
- **WHEN** an invigilator creates an examination whose `ends_at` is 30 minutes before its `closes_at`
- **THEN** the assessment platform refuses with 422, naming `ends_at`

### Requirement: Examination states
An examination SHALL be in exactly one of the states `draft`, `published`, or `closed`, and SHALL change state only as shown:

```mermaid
stateDiagram-v2
  [*] --> draft: created
  draft --> published: published
  published --> closed: closed on request, ends_at reached, closes_at passed with no attempt open, or delivery deleted
```

#### Scenario: Publishing a closed examination
- **WHEN** an invigilator publishes an examination that is closed
- **THEN** the assessment platform refuses with 409 and the code `examination_closed`

### Requirement: Practice examination
A practice examination admits its entries automatically. It SHALL be given `results_released` `at_completion` with `examinations:write` alone where its candidates read no solutions, and with `content:read` besides, or `results:release`, where they do, whatever its `solutions_shown`. Any other examination SHALL need `results:release` for it. While it is `at_completion`, a change that needs more than before, or gives another test whose solutions candidates read, SHALL need these scopes too.

#### Scenario: Release at completion set by an invigilator
- **WHEN** a staff member holding only the invigilator role creates an examination with `results_released` `at_completion`, admitted by an invigilator
- **THEN** the assessment platform refuses with 403 and names `results:release`, and creates no examination

#### Scenario: Practice examination of an invigilator
- **WHEN** a staff member holding only the invigilator role creates an examination with `admitted_by` `automatic`, `results_released` `at_completion`, and `candidates_read` `score_and_responses`, and publishes it, and a candidate ends their attempt
- **THEN** the candidate reads the result within 10 seconds

#### Scenario: Practice examination given admission by an invigilator
- **WHEN** a staff member holding only the invigilator role sets `admitted_by` to `invigilator` on that examination while it is a draft
- **THEN** the assessment platform refuses with 403 and names `results:release`, and the examination is as before

#### Scenario: Practice examination given solutions
- **WHEN** a staff member holding only the invigilator role sets `candidates_read` to `score_responses_and_solutions` on that examination, once published
- **THEN** the assessment platform refuses with 403 and names `results:release`, and the examination is as before

#### Scenario: Practice examination with solutions of an author
- **WHEN** a staff member holding the author and invigilator roles creates and publishes an examination with `admitted_by` `automatic`, `results_released` and `solutions_shown` `at_completion`, and `candidates_read` `score_responses_and_solutions`, and a candidate ends their attempt
- **THEN** the candidate reads the result and the solutions within 10 seconds

#### Scenario: Practice examination with solutions given admission by an invigilator
- **WHEN** that staff member sets `admitted_by` to `invigilator` on such an examination while it is a draft, its solutions still shown at completion
- **THEN** the assessment platform refuses with 403 and names `results:release`, and the examination is as before

#### Scenario: Another test in a practice examination with solutions
- **WHEN** a staff member holding only the invigilator role gives another test to such a draft
- **THEN** the assessment platform refuses with 403 and names `results:release`, and the examination is as before

### Requirement: Publication
Publishing an examination SHALL create a delivery of its test version in the kernel, with the review policy `none`, the examination's `ends_at`, and each setting that a requirement gives to its delivery, and SHALL issue an access code and a number (`specs/platform/entries` "Entry numbers") to each entry. The assessment platform SHALL refuse to publish an examination whose `closes_at` has passed, and SHALL leave it a draft when the kernel refuses the delivery, returning the kernel's reasons.

#### Scenario: Examination published
- **WHEN** an invigilator publishes a draft examination with 30 entries
- **THEN** the examination is `published`, names its delivery, and each of the 30 entries has an access code and a number

#### Scenario: Test with a vendor-defined interaction
- **WHEN** an invigilator publishes an examination whose test's item `q2` uses `qti-custom-interaction`
- **THEN** the assessment platform refuses with 422, naming `q2` and `qti-custom-interaction`, and the examination is still a draft

#### Scenario: Examination with an end
- **WHEN** an invigilator publishes an examination whose `ends_at` is 2027-01-11T12:30:00Z
- **THEN** the kernel returns the examination's delivery with that `ends_at`

#### Scenario: Settings of the question screen given to the delivery
- **WHEN** an administrator publishes an examination whose end waits for every answer and whose `time_warning_minutes` is 1
- **THEN** the kernel returns the examination's delivery with `end_waits_for_answers` true and `time_warning_minutes` 1

#### Scenario: Schedule given to the delivery
- **WHEN** an administrator publishes an examination whose parts `math` and `english` are scheduled from 08:30 to 09:25 and from 09:25 to 09:55 WIB
- **THEN** the kernel returns the examination's delivery with that `part_schedule`

### Requirement: Publication of what was read
A publication that names as `If-Match` the `ETag` of the examination as its client read it SHALL be of that state alone.

#### Scenario: Draft changed since it was read
- **WHEN** a client publishes a draft with the `If-Match` of the `ETag` it read, and a colleague has given the draft another title since, or does while the kernel is asked for the delivery
- **THEN** the assessment platform refuses with 412 and `precondition_failed`, and the examination is still a draft

### Requirement: Test version that the item bank lacks
The assessment platform SHALL refuse with 422, naming `test_version`, to publish an examination whose test version the item bank does not hold, to rescore one with such a version of its test, and to create or change one of such a version whose settings it checks against the test: its cohort scores, its context values, its schedule of test parts, or its rank.

#### Scenario: Version never stored
- **WHEN** an administrator creates an examination with a cohort score from version 7 of a test that has 1 version
- **THEN** the assessment platform refuses with 422, naming `test_version`, and no examination is created

#### Scenario: Version deleted after the draft was made
- **WHEN** another client of the kernel deletes the test of a draft, and an invigilator publishes the draft
- **THEN** the assessment platform refuses with 422, naming `test_version`, and the examination is still a draft

#### Scenario: Rescored with a version never stored
- **WHEN** an administrator rescores an examination with version 7 of its test, which has 1 version
- **THEN** the assessment platform refuses with 422, naming `test_version`, and no result changes

### Requirement: Outcomes that a mark can score
The assessment platform SHALL refuse to publish an examination whose test holds an item with an externally scored outcome that is no single `float` or `integer`, with 422 naming the item and the outcome, since no mark (`specs/platform/marking` "Recording a mark") could score it and no result with the item would be final.

#### Scenario: Outcome of text
- **WHEN** an invigilator publishes an examination whose test's item `q2` declares the outcome `REMARK` `human`, a single string
- **THEN** the assessment platform refuses with 422, naming `q2` and `REMARK`, and the examination is still a draft

### Requirement: Publication before the first candidate
The assessment platform SHALL publish an examination that has no entry, as one whose candidates are entered one by one while it is open, and SHALL add entries to it until it closes as to any other.

#### Scenario: Practice test opened before its first sale
- **WHEN** an invigilator publishes an examination with no entry, and adds a candidate record to it once it is open
- **THEN** the examination is `published` and names its delivery, and the entry has a number and an access code, which the assessment platform accepts

#### Scenario: Closed without a candidate
- **WHEN** an invigilator closes a published examination to which nobody was added
- **THEN** the examination is `closed`, and its results and its access codes are empty lists

### Requirement: Publication of a test with adaptive sections
A request that publishes an examination whose test has adaptive sections SHALL carry the CAT engine credentials that `specs/kernel/adaptive-delivery` "CAT engine credentials" requires. The assessment platform SHALL pass them to the kernel with the delivery, SHALL NOT store them, and SHALL NOT write them to a log, an audit record, or an event.

#### Scenario: Adaptive test published
- **WHEN** an invigilator publishes an examination whose test has one adaptive section, with the client identifier, secret, and token endpoint of its CAT engine
- **THEN** the examination is `published`, the kernel returns its delivery naming that engine, and the secret is found in no table, log line, audit record, or event of the assessment platform

#### Scenario: CAT engine credentials missing
- **WHEN** an invigilator publishes an examination whose test has an adaptive section, with no CAT engine credentials
- **THEN** the assessment platform refuses with 422, naming the engine reference, and the examination is still a draft

#### Scenario: Publication repeated with other credentials
- **WHEN** a publication that failed after the kernel created the delivery is repeated with another secret for the CAT engine
- **THEN** the examination is `published` and names a delivery created with the second secret

### Requirement: Delivery of a publication that failed
The assessment platform SHALL delete a delivery that a publication created in the kernel and that no examination names, as when the kernel's answer was lost and the draft was changed before the publication was repeated, within 26 hours of the publication, when no repeat can name it any more.

#### Scenario: Publication repeated with another end
- **WHEN** a publication fails after the kernel created the delivery, the draft is given another `ends_at`, and it is published
- **THEN** the examination names the second delivery, and 26 hours after the first publication the kernel holds that delivery alone

### Requirement: Changes to a published examination
Once an examination is published, a request SHALL change its title, and turn its score board off, in any state; its window, rooms, entries, contexts, and `offered_supports` until the close; `candidates_read`, `rank`, and `cohort_scores` until the first release; and another member, or fewer cohort scores, as its requirement allows. Any other change SHALL be refused with 409 and `examination_published`, or `examination_closed` once it is closed, or `results_released` after the first release.

#### Scenario: Window extended
- **WHEN** an invigilator changes the `closes_at` of a published examination from 12:00 to 12:30 at 11:50
- **THEN** an entry that has made no attempt starts one at 12:10

#### Scenario: Examination moved to the next day
- **WHEN** an administrator moves a published examination, no attempt of which has started, and each part of its `part_schedule`, by 24 hours
- **THEN** the examination and its delivery carry the new times, and a candidate who starts the next day begins in the first part

#### Scenario: Test version changed
- **WHEN** an invigilator changes the test version of a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_published`

#### Scenario: Admission changed after publication
- **WHEN** an administrator changes `admitted_by` of a published examination from `invigilator` to `automatic`
- **THEN** the assessment platform refuses with 409 and the code `examination_published`, and its waiting entries still wait

#### Scenario: Window of a closed examination
- **WHEN** an invigilator changes the `closes_at` of a closed examination
- **THEN** the assessment platform refuses with 409 and the code `examination_closed`

#### Scenario: What a candidate reads, after the first release
- **WHEN** an administrator changes what a candidate reads from `score` to `score_and_responses` after the examination's first release
- **THEN** the assessment platform refuses with 409 and the code `results_released`

### Requirement: Changing the end
A change of a published examination's `ends_at` SHALL change that of its delivery in the kernel, and SHALL be refused with the kernel's reasons, leaving the examination's `ends_at` as it was, when the kernel refuses it. A change that the kernel made and that the assessment platform answered with a failure SHALL be recorded for who asked for it, also once the examination has closed.

#### Scenario: End moved later
- **WHEN** an invigilator changes at 12:20 the `ends_at` of a published examination from 12:30 to 12:45
- **THEN** an attempt of it with time remaining in its test is in progress at 12:40, and the kernel returns the delivery with the `ends_at` 12:45

#### Scenario: End moved after it has passed
- **WHEN** an invigilator changes at 12:30:20 the `ends_at` of a published examination from 12:30:00 to 12:45:00
- **THEN** the assessment platform refuses with the kernel's reason, and the examination's `ends_at` is 12:30:00

#### Scenario: Examination that ended by a change whose answer was lost
- **WHEN** an invigilator moves the `closes_at` and the `ends_at` of a published examination from 14:50 to 14:01, the kernel takes the end, the assessment platform fails before it records it, and the kernel completes the attempts at 14:01
- **THEN** by 14:05 the examination is `closed` with the `ends_at` 14:01, and the audit trail names the invigilator

### Requirement: End of admission
From `closes_at`, or later in a suspension (`specs/platform/invigilation` "End of admission in a suspension"), the assessment platform SHALL start no attempt of the examination, and within 60 seconds after it SHALL refuse every entry that waits with no open attempt, and SHALL make every entry admitted with no open attempt `absent`, or `completed` when it has completed an attempt, ending its entry token.

#### Scenario: Waiting at the end of admission
- **WHEN** an entry that has made no attempt has waited since 11:59 and the examination's `closes_at` is 12:00:00
- **THEN** by 12:01:00 the entry is `refused`, and no attempt started

#### Scenario: Admitted at the end of admission
- **WHEN** an entry that has made no attempt was admitted at 11:58, its candidate has not pressed Start, and the examination's `closes_at` is 12:00:00
- **THEN** by 12:01:00 the entry is `absent`, no attempt started, and the start page says that the examination no longer admits candidates

### Requirement: Closing
An examination SHALL close when a request closes it, within 60 seconds after the kernel records its delivery closed, as it does at `ends_at`, or deleted, as another client of the tenant may once no attempt is open, or within 60 seconds after the later of its `closes_at` and the completion of its last open attempt, whichever comes first. A close due while no instance of the assessment platform ran SHALL be applied within 60 seconds of a start.

#### Scenario: Attempt in progress at the end of admission
- **WHEN** an examination's `closes_at` is 12:00:00, it states no `ends_at`, and an attempt with 20 minutes remaining is in progress at that time
- **THEN** the attempt continues, and the examination is `closed` within 60 seconds of the attempt's completion at 12:20

#### Scenario: Attempt in progress at the end
- **WHEN** an examination's `ends_at` is 12:30:00 and an attempt of it is in progress at that time
- **THEN** the kernel refuses a response the candidate saves at 12:30:01 and completes the attempt with a result, and within 60 seconds after the kernel closes the delivery the examination is `closed`

#### Scenario: Assessment platform stopped across the end
- **WHEN** the assessment platform is stopped from 12:25 to 12:40 and an examination's `ends_at` is 12:30
- **THEN** the kernel completes the examination's open attempts without it, and within 60 seconds of the assessment platform's start at 12:40 the examination is `closed`

#### Scenario: Delivery deleted by another client
- **WHEN** another client of the tenant deletes the delivery of a published examination in which one entry is completed with a final score and one waits
- **THEN** within 60 seconds the examination is `closed`, the completed entry is still `completed`, with no result, which the kernel deleted with the delivery, and the waiting one is `refused`

#### Scenario: Results read after the delivery is deleted
- **WHEN** another client of the tenant deletes the delivery of a closed examination with cohort scores and a rank, whose results are released, and an administrator then asks for its cohort scores
- **THEN** the computation ends without a score, the candidate reads of no rank still to come, and the record of their entry and the copy of their data are returned with what the assessment platform holds

### Requirement: What a close does
Closing SHALL refuse every waiting entry, SHALL make every entry admitted with no open attempt `absent`, or `completed` when it has completed an attempt, and SHALL leave the examination's delivery, where the kernel holds it, closed. A close on request SHALL also terminate every open attempt of the examination. A close that follows the delivery's `ends_at` SHALL terminate no attempt: the kernel completes them by its own clock (`specs/kernel/deliveries` "End of a delivery").

#### Scenario: Closed on request
- **WHEN** an invigilator closes a published examination in which 2 attempts are in progress, 1 entry waits, and 1 entry is admitted without having started
- **THEN** the examination is `closed`, the 2 attempts are completed, the waiting entry is `refused`, and the admitted one is `absent`

#### Scenario: Assessment platform's clock ahead of the kernel's
- **WHEN** the assessment platform's clock reads 12:30:30 while the kernel's reads 12:29:50, and an examination's `ends_at` is 12:30:00
- **THEN** the examination is `published`, its attempts are in progress, and a response a candidate saves is recorded

#### Scenario: Waiting entry at the end
- **WHEN** an entry waits as the kernel closes an examination's delivery at its `ends_at`
- **THEN** within 60 seconds the entry is refused and the examination is `closed`

### Requirement: Time of a close
A closed examination SHALL state as `closed_at` when it was closed, in a list too, beside the `closes_at` it had, which a close on request does not change.

#### Scenario: Closed before its time
- **WHEN** an invigilator closes at 10:12 an examination whose `closes_at` is 12:00, reads it, and lists the closed ones
- **THEN** both answers state 10:12 as its `closed_at` and 12:00 as its `closes_at`, and before the close neither held a `closed_at`

### Requirement: Closes beside long work
An instance of the assessment platform SHALL begin a due close, change of an end, or intervention in an attempt within 15 seconds, however long the cohort scores, erasures, score reports, and other such work take that is due on it, of the same organisation or of others.

#### Scenario: Long work of two other organisations
- **WHEN** an instance computes the cohort scores of 5,000 attempts for each of two organisations, and the close of an examination of a third is due at 10:00:00
- **THEN** the instance begins the close by 10:00:15, and both computations go on to their end

#### Scenario: Long work of the same organisation
- **WHEN** an examination's close is due while an instance computes the cohort scores of another examination of its organisation
- **THEN** the close begins within 15 seconds, without waiting for the computation

### Requirement: Deleting an examination
The assessment platform SHALL delete a draft at a request with `examinations:write`, and, at a request with `records:delete`, a closed one with its entries, incidents, marks, and its delivery in the kernel, however many entries it has, and SHALL refuse to delete a published one. From the answer on, no request, list, or export, nor a release or a rescoring it overtakes, SHALL find anything of it, whatever is left of its rows, which the assessment platform SHALL remove without another request.

#### Scenario: Published examination
- **WHEN** an administrator deletes a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_published`

#### Scenario: Closed examination and an invigilator
- **WHEN** a staff member holding only the invigilator role deletes a closed examination with 30 results
- **THEN** the assessment platform refuses with 403 and names `records:delete`

#### Scenario: Closed examination
- **WHEN** an administrator deletes a closed examination with 30 results
- **THEN** the examination and its entries are no longer retrievable, and the kernel no longer returns its delivery or the 30 results

#### Scenario: Release overtaken by a deletion
- **WHEN** an administrator deletes a closed examination while the release of its results waits for the kernel
- **THEN** the release is refused with 404 and the code `not_found`

#### Scenario: Rescoring overtaken by a deletion
- **WHEN** a closed examination is rescored once the kernel has deleted its delivery, and before its deletion is answered
- **THEN** the rescoring is refused with 404 and the code `not_found`

#### Scenario: Requests that wait for a deletion
- **WHEN** a list of candidates and a publication of a draft, and a release of a closed examination, each wait while the deletion of theirs is stored
- **THEN** each is refused with 404 and the code `not_found`

#### Scenario: Large examination deleted
- **WHEN** an administrator deletes an examination whose entries take longer to delete than the 30 seconds after which a statement of a request is ended
- **THEN** the deletion is answered with 204, and none of its rows is left once the assessment platform has removed them, 1,000 entries at a time

#### Scenario: Deletion cut off half-way
- **WHEN** the database fails while the rows of a deleted examination are removed
- **THEN** the examination, its entries, its export, and the numbers of its score reports are answered as unknown, no list holds it, a second deletion is refused with 404, and the rows are gone once the database answers again

### Requirement: Examination deleted as it was read
A deletion that names as `If-Match` the `ETag` of the examination as its client read it SHALL be refused, with 412 and `precondition_failed`, once the examination has been changed, published, or closed since, or one of its results released; an entry added to a draft SHALL not hold it back. A closed examination is compared before the kernel is asked to delete its results, and what a colleague changes of it after that SHALL be deleted with it.

#### Scenario: Examination published and closed since it was read
- **WHEN** an administrator reads a draft, a colleague publishes it and closes it with 30 results, and the administrator deletes it with the `If-Match` of the `ETag` read
- **THEN** the assessment platform refuses with 412 and `precondition_failed`, and the examination and its 30 results are kept

#### Scenario: Result released since it was read
- **WHEN** an administrator reads a closed examination, a colleague releases one of its results, and the administrator deletes it with the `If-Match` of the `ETag` read
- **THEN** the assessment platform refuses with 412 and `precondition_failed`, and the examination and its results are kept

#### Scenario: Draft changed as it is deleted
- **WHEN** an administrator deletes a draft with the `If-Match` of the `ETag` read, while the other title that a colleague gives it is stored
- **THEN** the assessment platform refuses with 412 and `precondition_failed`, and the draft has the other title

#### Scenario: Closed examination changed as it is deleted
- **WHEN** an administrator deletes a closed examination with the `If-Match` of the `ETag` read, and a colleague gives it another title once the kernel has deleted its results
- **THEN** the examination is deleted, and the answer says so

### Requirement: Score reports a deletion erases
Where the results of a closed examination are issued as score reports, the assessment platform SHALL return with it, read alone by a request with `records:delete`, how many are issued and not withdrawn, since its deletion erases them (`specs/platform/score-reports` "Reports erased with their results").

#### Scenario: Reports counted before the deletion
- **WHEN** an administrator and an invigilator read a closed examination of 3 results issued as score reports, one of which was withdrawn since and issued again
- **THEN** the administrator is told of 3 issued reports, and the invigilator of none

### Requirement: Retention of closed examinations
Only a staff session of an administrator SHALL give the organisation's closed examinations a retention, of 30 to 3,650 days since their close, or take it away; without one they stay. Within 24 hours after the retention of an examination has passed, and no sooner than 7 days after an administrator last changed it, the assessment platform SHALL delete the examination as at a request ("Deleting an examination"). A draft and a published examination have none.

#### Scenario: Retention given by a platform credential
- **WHEN** a platform credential carrying every scope gives the closed examinations of its organisation a retention
- **THEN** the assessment platform refuses with 403 and the code `administrator_required`

#### Scenario: Retention of closed examinations out of range
- **WHEN** an administrator gives closed examinations a retention of 29 days, and then of 3,651
- **THEN** the assessment platform refuses each with 422, naming `examination_retention_days`

#### Scenario: Retention of a closed examination passed
- **WHEN** an examination with results closed at 2027-03-01T12:00:00Z, in an organisation whose retention has been 90 days since 2027-02-01
- **THEN** it is returned at 2027-05-30T11:00:00Z, and at 2027-05-31T12:00:00Z neither it, its entries, nor, by the kernel, its results are

#### Scenario: Retention given with old examinations
- **WHEN** an administrator gives a retention of 365 days at 2027-03-01T12:00:00Z, in an organisation with an examination that closed two years before
- **THEN** the examination is returned at 2027-03-08T11:00:00Z, and no longer at 2027-03-09T12:00:00Z

#### Scenario: Retention taken away in time
- **WHEN** an administrator takes the retention away an hour before it has passed for the first examination
- **THEN** no examination is deleted

### Requirement: Day an examination is deleted
Where closed examinations have a retention, the assessment platform SHALL return with a closed one read alone when it is deleted at the earliest, `deletes_at`, and with the settings of the organisation the first to be deleted, when, and how many are within 24 hours from then.

#### Scenario: Day of one examination
- **WHEN** an invigilator reads an examination that closed at 2027-03-01T12:00:00Z, in an organisation whose retention has been 90 days since 2027-02-01
- **THEN** its `deletes_at` is 2027-05-30T12:00:00Z

#### Scenario: Old examinations told of
- **WHEN** an administrator gives a retention of 365 days at 2027-03-01T12:00:00Z, in an organisation with 3 examinations that closed more than 365 days ago, "Planets 2024" the first of them, and one that closed yesterday
- **THEN** the answer says that 3 are deleted from 2027-03-08T12:00:00Z on, "Planets 2024" first

### Requirement: Retention through a failure
A deletion the retention began and a failure cut short SHALL be completed, whatever the retention is by then, once the kernel has deleted the delivery, and before that only if the retention has still passed. Carried out twice, also by two instances at once, it SHALL leave what it leaves once, with one `examination.deleted` event.

#### Scenario: Retention taken away after the delivery is deleted
- **WHEN** the assessment platform's database fails once the kernel has deleted the delivery of an examination whose retention has passed, and an administrator then takes the retention away
- **THEN** the examination is deleted, and the event log holds one `examination.deleted` for it

#### Scenario: Retention taken away while the kernel is gone
- **WHEN** the kernel cannot be reached as the retention of an examination passes, and an administrator takes the retention away before it can be again
- **THEN** the examination and its results stay

#### Scenario: Two instances delete one examination
- **WHEN** two instances delete at the same moment an examination whose retention has passed
- **THEN** the examination is deleted, and the audit trail and the event log hold one record of it each

### Requirement: Listing examinations and entries
The assessment platform SHALL list an organisation's examinations, oldest or newest first, filterable by state and by test, each with its title, state, window, who admits its entries, and what its candidates read, and the entries of an examination, each with its candidate record's identifier, name and reference only for a request that also has `candidates:read`, its state as `specs/platform/admission` "Entry states" defines it, and the number of attempts it has made.

#### Scenario: Published examinations
- **WHEN** an invigilator lists examinations with the state `published` in an organisation that has one draft, two published, and one closed
- **THEN** the two published examinations are returned

#### Scenario: Examinations of one test
- **WHEN** an invigilator lists the examinations of a test of which one examination offers version 1 and another version 2
- **THEN** the two are returned, and no examination of another test

#### Scenario: Entries read by a proctoring service
- **WHEN** a platform credential with `examinations:read` and without `candidates:read` lists the entries of an examination
- **THEN** each entry holds its candidate record's identifier and no name or reference

#### Scenario: Newest first
- **WHEN** an invigilator lists an organisation's 3 examinations newest first, 2 a page
- **THEN** the first page holds the two created last, the last one first, and the second page the one created first

### Requirement: Rooms of an examination
An examination SHALL hold up to 1,000 rooms, each named once by 1 to 100 characters, which a request with `examinations:write` gives it whole until its close. It SHALL be answered with them in the order given, after them with every other room that an entry not withdrawn states, and, for each and for those without a room, with how many such entries it has and how many of these a change of rooms gives another (`specs/platform/entries` "Rooms given to many at once").

#### Scenario: Rooms named before their candidates
- **WHEN** an administrator gives a draft of 60 entries that state no room the rooms "Lab 2", "Lab 1", and "Lab 3"
- **THEN** it is answered with the three in that order, each without an entry, and with 60 entries without a room

#### Scenario: Room of a list beside those named
- **WHEN** a list then enters 2 candidates in "Lab 4", which the draft does not name
- **THEN** the draft is answered with "Lab 4" after the three, with 2 entries

#### Scenario: Room left out while somebody is in it
- **WHEN** a request gives an examination "Lab 1" alone in the place of "Lab 1", "Lab 2", and "Lab 3", while 20 of its entries are in "Lab 2", and none is in "Lab 3"
- **THEN** it is answered with "Lab 1" and, after it and without hours of its own, "Lab 2" with its 20 entries

### Requirement: Renaming a room
A change of an examination SHALL rename each of its rooms that a room given states as `renamed_from`: every entry in the room, one that has begun included, and every assignment to it SHALL state the new name from then on. The audit trail SHALL hold the record of the examination's change alone. A signature of its report SHALL stay one of the former name. The change SHALL be refused with 422 where the examination has no room of the former name, or has another of the new one.

#### Scenario: Room typed wrongly
- **WHEN** an administrator renames "Lab Komuter 1", which has 20 entries, 3 of them with an attempt, and to which "Sari" is assigned, to "Lab Komputer 1"
- **THEN** the 20 entries are in "Lab Komputer 1", "Sari" is assigned to it and to no "Lab Komuter 1", the audit trail holds one record more, and a candidate who enters an access code printed before reads "Lab Komputer 1"

#### Scenario: Room renamed after its report was signed
- **WHEN** "Sari" signs the report of "Lab 2", an administrator then renames the room "Lab 2A", and "Sari" signs the report of that
- **THEN** the report of "Lab 2A" holds the second signature alone, and that of the whole holds both, the first as one of a report changed since

#### Scenario: Name of another room
- **WHEN** a request renames "Lab 1" to "Lab 2", which the examination has too
- **THEN** the assessment platform refuses with 422, naming `/rooms/0/name`, and every entry stays in the room it was in

### Requirement: Test of a listed examination
Each examination listed SHALL name the test it offers, with the title of its version once a list of the tests has shown that version, so that who chooses a make-up examination tells it from an examination of another test.

#### Scenario: Make-up examination among others
- **WHEN** an invigilator lists the published examinations, one of the test "Mathematics XI, form B", and one of a test that no list of the tests has shown
- **THEN** each names its test, and the first alone the title "Mathematics XI, form B"

### Requirement: Entries that the reader covers
With an examination read alone, the assessment platform SHALL return how many entries it has that are not withdrawn, of those that the reader's assignments cover (`specs/platform/assignments`), and whether these assignments cover every entry of it, whatever its room.

#### Scenario: Readers of an examination with two rooms
- **WHEN** an administrator reads an examination with 20 entries in "Lab 2" and 20 in "Lab 3", and then the invigilator assigned to "Lab 2", and one with no assignment to it
- **THEN** the administrator is told of 40 and that every entry is covered, the second of 20, and the third of none, and both that not every one is

### Requirement: Candidates who did not take an examination
With an examination read alone, the assessment platform SHALL return how many of its entries are `absent` or `refused` (`specs/platform/admission` "Entry states"), of those that the reader's assignments cover (`specs/platform/assignments`), so that whoever waited for admission until the close is counted.

#### Scenario: Two rooms of a closed examination
- **WHEN** an examination is closed in which a candidate of "Lab 2" waited until the close, and another of "Lab 2" and one of "Lab 3" never entered their access code, and an administrator reads it, and then an invigilator assigned to "Lab 2"
- **THEN** the administrator is told of 3 who did not take it, and the invigilator of 2

### Requirement: Access codes in use
With each examination it lists, and with one read alone, the assessment platform SHALL return whether an access code of it was accepted for an entry that is not withdrawn, before which its codes are still to be handed out.

#### Scenario: First candidate to enter
- **WHEN** an invigilator lists an examination that is open before anybody has entered it, and again once the first candidate has entered their access code
- **THEN** the first answer says that no access code of it was used, and the second that one was

### Requirement: What an examination awaits
With each examination it lists, and with one read alone, the assessment platform SHALL return what it awaits of staff: the number of its entries that wait for admission, of those that the reader's assignments cover (`specs/platform/assignments`); to a request with `marks:write`, that of its responses that await a mark, or, without `marks:read`, of those its marker may mark; and to one with `results:read`, those of its completed entries to release, of those not final, and of its keys in doubt.

#### Scenario: What an invigilator is told
- **WHEN** a staff member holding only the invigilator role lists the examinations that await something in an organisation in which an entry of the first waits, a response of the second awaits a mark, and the results of the closed third are not released
- **THEN** the first alone is returned, without a number of responses to mark or of results to release

#### Scenario: What an invigilator who marks is told
- **WHEN** two marks settle a response, and one that differs from its first awaits adjudication, and a staff member holding the invigilator and the marker role, who gave the second mark of each, lists the examinations that await something, as does another holding both, who marked neither
- **THEN** the first is not returned the examination, which awaits nothing of them whether or not the two marks agree, and the other is, with 1 response to mark

### Requirement: Whether an examination was marked
With an examination read alone, the assessment platform SHALL return to a request with `marks:read` whether a mark of a marker counts in it, so that its markers are compared (`specs/platform/marking` "Markers beside each other") also once no response awaits a mark.

#### Scenario: Examination whose responses are all marked
- **WHEN** an administrator reads an examination none of whose responses awaits a mark, before a marker has marked one, after one has, and once a rescoring has let every mark go, and a coordinator reads it while the marks count
- **THEN** the administrator is told that it was not marked, that it was, and that it was not, and the coordinator nothing of it

### Requirement: Listing examinations by what they await
The assessment platform SHALL list, on request, only the examinations that await something whose number the request may read, or only the others, where a release is awaited of a closed examination whose candidates read something of their results.

#### Scenario: Examinations that await the staff
- **WHEN** an administrator lists the examinations that await something in an organisation in which an entry of the first waits, a response of the second awaits a mark, the results of the closed third are not released, those of the closed fourth are, and those of the closed fifth are not while its candidates read `nothing`
- **THEN** the first three are returned, each with its number, and the fourth and the fifth when the administrator lists the others

#### Scenario: Entry that waits in another room
- **WHEN** the invigilator assigned to "Lab 2" lists the examinations that await something while one candidate waits in "Lab 3" of the same examination, and again once 2 wait in "Lab 2" too
- **THEN** the first list leaves the examination out, which the list of the others holds, and the second returns it with 2 entries that wait

### Requirement: Papers of unequal worth
With a draft examination read alone whose test it assembled with a score in points, the assessment platform SHALL return as `paper_points` the points of the paper worth least and of the one worth most, and the sections that make the difference, each with its title and how many of its items a candidate is given: of each section as many items as it presents, those worth least and those worth most. It SHALL return nothing where every paper is worth the same or an item declares no maximum.

#### Scenario: Two of four essays
- **WHEN** a coordinator reads the draft of an examination whose test gives each candidate five questions of 3 points and, from the section "Essays", 2 of 4 questions of 1, 2, 3, and 5 points
- **THEN** it says that the papers are worth 18 to 23 points, and names "Essays" with 2 of 4 items

#### Scenario: Score turned to one out of 100
- **WHEN** the draft then offers the next version of the test, which has the same sections and a score out of 100
- **THEN** it says nothing of the points of its papers

### Requirement: Items shared with another examination
With an examination read alone, the assessment platform SHALL return each other examination of the organisation, published or closed, whose test version can present an item of the same QTI identifier as this examination's, whatever its test: its title, when it opens, the number of those items, whether it offers the same version of the same test, and, only to a request that also has `content:read`, the titles of the first 3 of them. It SHALL return at most 20: those opening last, the last first.

#### Scenario: Morning and afternoon examinations
- **WHEN** an administrator reads the draft of the afternoon examination, whose version of the test "UTBK" shares 6 items with the published morning examination's version
- **THEN** the draft is returned naming the morning examination, and when it opens, with 6 shared items, not as one of the same test, and the titles of the first 3

#### Scenario: Second session of the same test
- **WHEN** an administrator reads the draft of session B, which offers the same version of the test "UTBK" as the published session A
- **THEN** the draft is returned naming session A as an examination of the same test

#### Scenario: Shared items read by an invigilator
- **WHEN** a staff member holding only the invigilator role reads the same draft
- **THEN** it names the morning examination with 6 shared items, and no title of an item

#### Scenario: Examinations of different tests
- **WHEN** an administrator reads an examination of the test "Tryout 3" that can present 3 items which a published examination of the test "Tryout 2" can present too
- **THEN** it names the examination of "Tryout 2" with 3 shared items

#### Scenario: Items that many examinations can present
- **WHEN** an administrator reads an examination, and 99 others can present items of its test version
- **THEN** it names the 20 of them that open last, the last first

### Requirement: Shared items annulled in another examination
Of a draft, each examination returned as sharing items with it SHALL say how many of these are annulled there ("Questions annulled in another examination" of `specs/platform/rescoring`), and, only to a request that also has `content:read`, their titles. Those in which one is annulled SHALL come before the others. A draft whose shared items cannot be told with this SHALL be returned without them.

#### Scenario: Question annulled in the morning
- **WHEN** an administrator annuls "Question 4" in the morning examination, and reads the draft of the afternoon examination, which shares 6 items with it
- **THEN** the draft names the morning examination with 6 shared items, 1 of them annulled, "Question 4"

#### Scenario: Annulled question read by an invigilator
- **WHEN** a staff member holding only the invigilator role reads the same draft
- **THEN** it names the morning examination with 1 item annulled, and no title of it

### Requirement: Latest version of a draft's test
A draft read alone SHALL state the number of the latest version of its test, which is greater than that of the version it offers where the test was changed since, and then of what it names as held in an earlier version whether the latest version of the test holds the latest. Where the kernel does not say so within 1 second, it SHALL be returned without the number.

#### Scenario: Draft of an earlier version of its test
- **WHEN** an administrator reads a draft that offers version 1 of a test, before and after version 2 is stored
- **THEN** it states 1 and then 2 as the latest version, and 1 as the one it offers

### Requirement: Content of a draft with a later version
A draft read alone SHALL name each question, passage, and section, such as a question set, that its test version holds in an earlier version than the item bank has (`specs/kernel/content-repository` "Pinned content with a later version"): its identifier, both versions, the earlier version that the latest is again, if any, and, only to a request that also has `content:read`, its title. Where the kernel does not say so within 1 second, it SHALL be returned without them.

#### Scenario: Question corrected before anybody sat
- **WHEN** an author corrects the key of a question, and then the text of a passage, that version 1 of a test holds, and an administrator reads a draft that offers this version, and again once it offers a version of the test stored since
- **THEN** the draft names the question and the passage, each at version 1 with 2 as the latest, and then neither

#### Scenario: Question put back before anybody sat
- **WHEN** a draft offers a test that holds version 2 of a question, which corrected its key, version 3 has the key of version 1 again, and the test is stored with version 2 of the question and then with version 3
- **THEN** the draft names the question at version 2, with 3 as the latest and as version 1 again, each time, and says that the latest version of the test holds it so after the second alone

#### Scenario: Question set from which a question was taken
- **WHEN** an author takes a question out of a question set of the test, and an administrator reads the draft
- **THEN** the draft names the question set, at version 1 with 2 as the latest

#### Scenario: Corrected question read by an invigilator
- **WHEN** a staff member holding only the invigilator role reads the draft whose test holds the question before it was corrected
- **THEN** it names the question and its versions without its title

### Requirement: What a publication does not take over
The answer to a publication SHALL name what was corrected, or annulled in another examination, and is not in force in the examination published, as the count of a release does (`specs/platform/results-release` "Corrections not taken over"), with titles only to a request that also has `content:read`. Where the kernel does not say so within 1 second, it SHALL be answered without.

#### Scenario: Examination published with a wrong key
- **WHEN** a program publishes an examination of the version of a test before a question of it was corrected, and one of the version that holds the correction
- **THEN** both are published, and the answer names the question for the first and nothing for the second

#### Scenario: Passage corrected before the publication
- **WHEN** a program publishes an examination after a passage of its test was corrected and a question was taken out of its question set
- **THEN** it is published, and the answer names the passage and the question set, each as what it is
