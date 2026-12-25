# platform/examinations Specification

## Purpose

Defines an examination: one test version offered to a list of candidates within a window, with its attempt limit, its marking and release settings, its entries and their access codes, and its states.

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
  published --> closed: closed on request, ends_at reached, or closes_at passed with no attempt open
```

#### Scenario: Publishing a closed examination
- **WHEN** an invigilator publishes an examination that is closed
- **THEN** the assessment platform refuses with 409 and the code `examination_closed`

### Requirement: Entries
An entry SHALL place one candidate record in one examination, at most once. The assessment platform SHALL add entries to a draft or a published examination for the candidate records a request names, and an entry added to a published examination SHALL receive its number and access code when it is added, which the answer SHALL disclose once, to a request that "Disclosing access codes" gives the code, so that a candidate added on the day is handed their code without a download of every other.

#### Scenario: Candidate added twice
- **WHEN** an invigilator adds a candidate record to an examination that already has an entry for it
- **THEN** the examination still has one entry for that candidate record

#### Scenario: Candidate added on the day
- **WHEN** an invigilator adds a candidate record to a published examination, and repeats the request with its idempotency key
- **THEN** the answer holds the new entry's number and access code, which the entry page accepts, and the answer to the repeat holds no access code

### Requirement: Entries from a group
Adding a group to an examination SHALL create an entry for each candidate record that belongs to the group at that moment, and a later change to the group SHALL leave the examination's entries as they are.

#### Scenario: Member added after the group was entered
- **WHEN** an invigilator adds the group "Year 12" of 30 candidate records to an examination, and a thirty-first candidate record then joins "Year 12"
- **THEN** the examination has 30 entries

### Requirement: Publication
Publishing an examination SHALL create a delivery of its test version in the kernel, with the review policy `none`, the examination's `ends_at`, and each setting that a requirement of this spec gives to its delivery, and SHALL issue an access code and a number ("Entry numbers") to each entry. The assessment platform SHALL refuse to publish an examination whose `closes_at` has passed, and SHALL leave it a draft when the kernel refuses the delivery, returning the kernel's reasons.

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

#### Scenario: Rules of an examination given to the delivery
- **WHEN** an administrator publishes an examination whose answers are final when chosen, whose parts `math` and `english` are scheduled from 08:30 to 09:25 and from 09:25 to 09:55 WIB, and whose `exposure_limit_percent` is 40
- **THEN** the kernel returns the examination's delivery with `answers_final_when_chosen` true, that `part_schedule`, and `exposure_limit_percent` 40

### Requirement: Publication before the first candidate
The assessment platform SHALL publish an examination that has no entry, as one whose candidates are entered one by one while it is open, and SHALL add entries to it until it closes as to any other.

#### Scenario: Practice test opened before its first sale
- **WHEN** an invigilator publishes an examination with no entry, and adds a candidate record to it once it is open
- **THEN** the examination is `published` and names its delivery, and the entry has a number and an access code, which the assessment platform accepts

#### Scenario: Closed without a candidate
- **WHEN** an invigilator closes a published examination to which nobody was added
- **THEN** the examination is `closed`, and its results and its access codes are empty lists

### Requirement: Delivery of a publication that failed
The assessment platform SHALL delete a delivery that a publication created in the kernel and that no examination names, as when the kernel's answer was lost and the draft was changed before the publication was repeated, within 26 hours of the publication, when no repeat can name it any more.

#### Scenario: Publication repeated with another end
- **WHEN** a publication fails after the kernel created the delivery, the draft is given another `ends_at`, and it is published
- **THEN** the examination names the second delivery, and 26 hours after the first publication the kernel holds that delivery alone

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

### Requirement: Context of the attempts
An examination MAY state values for context variables, of at most 65,536 bytes of JSON and 1,000 values of JSON counted as those of a request's body, which a request MAY change until the examination is closed. The assessment platform SHALL give them to the kernel with each attempt it starts in the examination from then on, as "Context of an entry" states, with the entry's room, where it has one, as the environment identifier (`specs/kernel/attempts` "Context for the attempt").

#### Scenario: Room read as the environment identifier
- **WHEN** an entry in the room `lab-3` starts an attempt of a test whose item sets the outcome `ROOM` from `QTI_CONTEXT.environmentIdentifier`
- **THEN** the attempt's result holds `lab-3` for `ROOM`

#### Scenario: Context variable of an examination
- **WHEN** an examination states `"B2"` for the context variable `COHORT`, and an entry of it starts an attempt of a test whose item sets the outcome `GROUP` from `COHORT`
- **THEN** the attempt's result holds `"B2"` for `GROUP`

#### Scenario: Context too long
- **WHEN** a request gives an examination a context variable a text of 65,536
- **THEN** the assessment platform refuses it, naming the member

### Requirement: Context the kernel refuses
The assessment platform SHALL refuse with 422, naming each `/context_values/<variable>`, the context values the kernel would refuse at the start (`specs/kernel/attempts` "Context for the attempt"), when a request gives them or changes the test, and, naming the entry, at publication. A start the kernel still refuses SHALL leave the entry `admitted` without an attempt, refused with 409 and `examination_settings_refused` with the kernel's reasons.

#### Scenario: Value the test does not declare
- **WHEN** an invigilator gives a published examination a value for `COHRT`, a context variable no item of its test declares, and an integer for `COHORT`, which an item declares a string
- **THEN** the assessment platform refuses with 422, naming `/context_values/COHRT` and `/context_values/COHORT`, and the examination's context is unchanged

#### Scenario: Every waiting entry admitted with a refused context
- **WHEN** an invigilator admits every waiting entry of a published examination, with 3 entries waiting, whose context the kernel refuses at the start, as a value of `COHRT` that no item of its test declares
- **THEN** the 3 entries are `admitted`, and the start of each is refused with 409 and `examination_settings_refused`, naming `/context_values/COHRT` as the kernel does, and leaves it `admitted` with no attempt

#### Scenario: Context corrected after a refusal
- **WHEN** the invigilator then replaces `COHRT` with `COHORT`, which an item declares, and the candidate presses Start again
- **THEN** the attempt starts, and the entry has made 1 attempt

### Requirement: Changes to a published examination
Once an examination is published, a request SHALL change its title, and turn its score board off, in any state; its window, entries, contexts, and `offered_supports` until the close; `candidates_read`, `rank`, and `cohort_scores` until the first release; and another member as its requirement allows. Any other change SHALL be refused with 409 and the code `examination_published`, or `examination_closed` once it is closed, or `results_released` after the first release.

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
A change of a published examination's `ends_at` SHALL change that of its delivery in the kernel, and SHALL be refused with the kernel's reasons, leaving the examination's `ends_at` as it was, when the kernel refuses it.

#### Scenario: End moved later
- **WHEN** an invigilator changes at 12:20 the `ends_at` of a published examination from 12:30 to 12:45
- **THEN** an attempt of it with time remaining in its test is in progress at 12:40, and the kernel returns the delivery with the `ends_at` 12:45

#### Scenario: End moved after it has passed
- **WHEN** an invigilator changes at 12:30:20 the `ends_at` of a published examination from 12:30:00 to 12:45:00
- **THEN** the assessment platform refuses with the kernel's reason, and the examination's `ends_at` is 12:30:00

### Requirement: Access codes
An access code SHALL be 12 characters of the 32-symbol alphabet of digits and capital letters without `I`, `L`, `O`, and `U`, chosen at random and unique among the entries of the installation. The assessment platform SHALL read a code a candidate types without regard to case, spaces, or hyphens, taking `I` and `L` as `1` and `O` as `0`.

#### Scenario: Code typed in lower case with hyphens
- **WHEN** the entry's access code is `7K3M9QX2T4HW` and the candidate types `7k3m-9qx2-t4hw`
- **THEN** the assessment platform reads it as that entry's access code

#### Scenario: Letter O typed for zero
- **WHEN** the entry's access code is `0A1B2C3D4E5F` and the candidate types `OAIB2C3D4E5F`
- **THEN** the assessment platform reads it as that entry's access code

### Requirement: Disclosing access codes
The assessment platform SHALL return the access codes of a published examination, each with its entry's number and the link that enters with it (`specs/platform/candidate-interface` "Access code in the address"), to a request with `examinations:write` and to no other, with the candidate's name and reference where it also has `candidates:read`: as JSON a page at a time, or as comma-separated values in one file, in order of reference, or of entry number without `candidates:read`.

#### Scenario: List for the examination room
- **WHEN** an invigilator downloads the access codes of an examination with 30 entries as comma-separated values
- **THEN** the file has 30 rows, each with an entry number, a reference, a name, an access code, and the link that enters with it

#### Scenario: List without candidate records
- **WHEN** a platform credential with `examinations:write` and without `candidates:read` downloads the access codes of that examination
- **THEN** the file has 30 rows in order of entry number, each with an entry number, an access code, and its link, and no name or reference

#### Scenario: Access codes a page at a time
- **WHEN** an invigilator reads the access codes of an examination with 5 entries as JSON with a `limit` of 2, follows the cursors, and downloads them as comma-separated values with the same `limit`
- **THEN** the pages hold 2, 2, and 1 codes, each entry's once, and the file holds all 5

#### Scenario: Entry read without the scope
- **WHEN** a platform credential with only `examinations:read` retrieves an entry
- **THEN** the response holds no access code

### Requirement: Replacing an access code
The assessment platform SHALL issue a new access code to an entry on request, and SHALL from then refuse the earlier one.

#### Scenario: Code seen by another candidate
- **WHEN** an invigilator replaces the access code of an entry
- **THEN** the earlier code is refused as an unknown code and the new one is accepted

### Requirement: Deleting an entry of a draft
The assessment platform SHALL delete an entry of a draft on request, after which the candidate record can be entered again, and SHALL refuse to delete an entry of a published or a closed examination.

#### Scenario: Wrong candidate entered
- **WHEN** an invigilator deletes the entry of a candidate from a draft, and then adds the candidate again
- **THEN** the draft has no entry of the candidate after the first, and one after the second

#### Scenario: Published meanwhile
- **WHEN** an invigilator deletes an entry of an examination that a colleague has published
- **THEN** the assessment platform refuses with 409 and the code `examination_published`, and the entry's access code still works

### Requirement: Withdrawing an entry
The assessment platform SHALL withdraw an entry of a published examination on request, and of a closed one as "Withdrawal after the close" states. From then on its access code is refused, its entry token ends, and it has neither a rank, a row on the score board, nor an issued score report. It SHALL refuse to withdraw an entry whose attempt is open or that is waiting.

#### Scenario: Candidate who will not sit
- **WHEN** an invigilator withdraws an entry that has no attempt
- **THEN** the entry is listed as withdrawn and its access code is refused

#### Scenario: Attempt in progress
- **WHEN** an invigilator withdraws an entry whose attempt is in progress
- **THEN** the assessment platform refuses with 409 and the code `attempt_open`

#### Scenario: Entry waiting
- **WHEN** an invigilator withdraws an entry that is waiting with no attempt
- **THEN** the assessment platform refuses with 409 and the code `entry_waiting`, and the withdrawal repeated after the invigilator refuses the entry is accepted

#### Scenario: Entry admitted before its start
- **WHEN** an invigilator withdraws an entry that is admitted and whose candidate has not pressed Start
- **THEN** the entry is withdrawn, and the start its entry token then asks for is refused as unauthenticated

### Requirement: Reinstating an entry
The assessment platform SHALL reinstate a withdrawn entry on request, after the close as "Withdrawal after the close" states, except one moved to another examination that holds the entry the move added ("Record of a move"), which it SHALL refuse with 409 and the code `entry_moved`. The entry SHALL be as it was before the withdrawal, with its access code, which is accepted again, and the attempts it has made, with their results.

#### Scenario: Withdrawn by mistake
- **WHEN** an invigilator withdraws an entry that has no attempt, and then reinstates it
- **THEN** the entry is `absent`, and its access code, refused while it was withdrawn, is accepted

#### Scenario: Reinstated after an attempt
- **WHEN** an invigilator reinstates an entry that was withdrawn after it completed an attempt
- **THEN** the entry is `completed` and names that attempt

#### Scenario: Entry moved to a make-up examination
- **WHEN** an invigilator reinstates an entry that was moved to the make-up examination
- **THEN** the assessment platform refuses with 409 and the code `entry_moved`, and the candidate record has one entry that is not withdrawn

### Requirement: Withdrawal after the close
From the close, released or not, the assessment platform SHALL withdraw and reinstate an entry at a request with `results:release` that gives a reason of 1 to 500 characters; until then at one with `examinations:write`, which may give one. It SHALL refuse with 409 and the code `examination_changed` a request the close overtakes.

#### Scenario: Cheating found in a recording
- **WHEN** a staff member with `results:release` and without `examinations:write` withdraws, a week after the release, the first of three ranked entries with the reason "Another person in the recording of 09:14"
- **THEN** the second is ranked 1 of 2, and within 60 seconds the public page of the first one's score report says that it is withdrawn, and shows neither the name nor a score

#### Scenario: Reason left out
- **WHEN** an entry of a closed examination is withdrawn with no reason
- **THEN** the assessment platform refuses with 422 and `invalid_request`, naming `/reason`, and the entry is not withdrawn

#### Scenario: Withdrawn by who held the examination
- **WHEN** an invigilator, who has `examinations:write` and not `results:release`, withdraws an entry of a closed examination
- **THEN** the assessment platform refuses with 403 and names `results:release`

#### Scenario: Suspicion refuted
- **WHEN** the entry is reinstated with the reason "Identity confirmed on 14 May"
- **THEN** it is ranked 1 of 3 again, its candidate reads the released result with the same access code, and a score report is issued under another number

#### Scenario: Closed as the withdrawal arrives
- **WHEN** an invigilator withdraws an entry while a colleague's close of the examination commits
- **THEN** the assessment platform refuses with 409 and the code `examination_changed`, and the entry is not withdrawn

### Requirement: Record of a withdrawal
Each withdrawal and reinstatement SHALL be kept with its reason, if it has one, its actor, and its time, which the result of each attempt of the entry, the record of the entry, and the report of the examination give. No event, audit record, public page, export, or answer to a candidate SHALL hold the reason.

#### Scenario: Who took a result away
- **WHEN** an administrator reads the result of an attempt whose entry a colleague withdrew after the close and reinstated a day later
- **THEN** it lists both, each with its reason, its time, and the colleague, and says that the entry is not withdrawn

#### Scenario: Report signed before the withdrawal
- **WHEN** an entry is withdrawn after the invigilator signed the report of the examination
- **THEN** the report lists the withdrawal with its reason, and gives the signature as one of a report changed since

### Requirement: End of admission
From `closes_at` the assessment platform SHALL start no attempt of the examination, and within 60 seconds after it SHALL refuse every entry that waits with no open attempt, and SHALL make every entry admitted with no open attempt `absent`, or `completed` when it has completed an attempt, ending its entry token.

#### Scenario: Waiting at the end of admission
- **WHEN** an entry that has made no attempt has waited since 11:59 and the examination's `closes_at` is 12:00:00
- **THEN** by 12:01:00 the entry is refused and `absent`, and no attempt started

#### Scenario: Admitted at the end of admission
- **WHEN** an entry that has made no attempt was admitted at 11:58, its candidate has not pressed Start, and the examination's `closes_at` is 12:00:00
- **THEN** by 12:01:00 the entry is `absent`, no attempt started, and the start page says that the examination no longer admits candidates

### Requirement: Closing
An examination SHALL close when a request closes it, within 60 seconds after the kernel records its delivery closed, as it does at `ends_at`, or within 60 seconds after the later of its `closes_at` and the completion of its last open attempt, whichever comes first. A close due while no instance of the assessment platform ran SHALL be applied within 60 seconds of a start.

#### Scenario: Attempt in progress at the end of admission
- **WHEN** an examination's `closes_at` is 12:00:00, it states no `ends_at`, and an attempt with 20 minutes remaining is in progress at that time
- **THEN** the attempt continues, and the examination is `closed` within 60 seconds of the attempt's completion at 12:20

#### Scenario: Attempt in progress at the end
- **WHEN** an examination's `ends_at` is 12:30:00 and an attempt of it is in progress at that time
- **THEN** the kernel refuses a response the candidate saves at 12:30:01 and completes the attempt with a result, and within 60 seconds after the kernel closes the delivery the examination is `closed`

#### Scenario: Assessment platform stopped across the end
- **WHEN** the assessment platform is stopped from 12:25 to 12:40 and an examination's `ends_at` is 12:30
- **THEN** the kernel completes the examination's open attempts without it, and within 60 seconds of the assessment platform's start at 12:40 the examination is `closed`

### Requirement: Closes beside long work
An instance of the assessment platform SHALL begin a due close, change of an end, or intervention in an attempt within 15 seconds, however long the cohort scores, erasures, score reports, and other such work take that is due on it, of the same organisation or of others.

#### Scenario: Long work of two other organisations
- **WHEN** an instance computes the cohort scores of 5,000 attempts for each of two organisations, and the close of an examination of a third is due at 10:00:00
- **THEN** the instance begins the close by 10:00:15, and both computations go on to their end

#### Scenario: Long work of the same organisation
- **WHEN** an examination's close is due while an instance computes the cohort scores of another examination of its organisation
- **THEN** the close begins within 15 seconds, without waiting for the computation

### Requirement: What a close does
Closing SHALL refuse every waiting entry, SHALL make every entry admitted with no open attempt `absent`, or `completed` when it has completed an attempt, and SHALL leave the examination's delivery closed in the kernel. A close on request SHALL also terminate every open attempt of the examination. A close that follows the delivery's `ends_at` SHALL terminate no attempt: the kernel completes them by its own clock (`specs/kernel/deliveries` "End of a delivery").

#### Scenario: Closed on request
- **WHEN** an invigilator closes a published examination in which 2 attempts are in progress, 1 entry waits, and 1 entry is admitted without having started
- **THEN** the examination is `closed`, the 2 attempts are completed, the waiting entry is refused, and the admitted one is `absent`

#### Scenario: Assessment platform's clock ahead of the kernel's
- **WHEN** the assessment platform's clock reads 12:30:30 while the kernel's reads 12:29:50, and an examination's `ends_at` is 12:30:00
- **THEN** the examination is `published`, its attempts are in progress, and a response a candidate saves is recorded

#### Scenario: Waiting entry at the end
- **WHEN** an entry waits as the kernel closes an examination's delivery at its `ends_at`
- **THEN** within 60 seconds the entry is refused and the examination is `closed`

### Requirement: Deleting an examination
The assessment platform SHALL delete a draft examination at a request with `examinations:write`, and, at a request with `records:delete`, a closed one with its entries, incidents, marks, and its delivery in the kernel, and SHALL refuse to delete a published one.

#### Scenario: Published examination
- **WHEN** an administrator deletes a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_published`

#### Scenario: Closed examination and an invigilator
- **WHEN** a staff member holding only the invigilator role deletes a closed examination with 30 results
- **THEN** the assessment platform refuses with 403 and names `records:delete`

#### Scenario: Closed examination
- **WHEN** an administrator deletes a closed examination with 30 results
- **THEN** the examination and its entries are no longer retrievable, and the kernel no longer returns its delivery or the 30 results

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

### Requirement: Day an examination is deleted
Where closed examinations have a retention, the assessment platform SHALL return with a closed one read alone when it is deleted at the earliest, `deletes_at`, and with the settings of the organisation the first to be deleted, when, and how many are within 24 hours from then.

#### Scenario: Day of one examination
- **WHEN** an invigilator reads an examination that closed at 2027-03-01T12:00:00Z, in an organisation whose retention has been 90 days since 2027-02-01
- **THEN** its `deletes_at` is 2027-05-30T12:00:00Z

#### Scenario: Old examinations told of
- **WHEN** an administrator gives a retention of 365 days at 2027-03-01T12:00:00Z, in an organisation with 3 examinations that closed more than 365 days ago, "Planets 2024" the first of them, and one that closed yesterday
- **THEN** the answer says that 3 are deleted from 2027-03-08T12:00:00Z on, "Planets 2024" first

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

### Requirement: What an examination awaits
With each examination it lists, and with one read alone, the assessment platform SHALL return what it awaits of the staff: the number of its entries that wait for admission, the number of its responses that await a mark to a request that also has `marks:write`, and the number of its completed entries whose results are not released to one that also has `results:read`. With one read alone it SHALL return the number of its entries that are not withdrawn.

#### Scenario: What an invigilator is told
- **WHEN** a staff member holding only the invigilator role lists the examinations of that organisation that await something
- **THEN** the first alone is returned, without a number of responses to mark or of results to release

### Requirement: First release of an examination
With one examination read alone, the assessment platform SHALL return when its first result was released, `first_released_at`, once one is, after which what its candidates read, its cohort scores, and its rank do not change, so that a screen offers no change it would refuse.

#### Scenario: Settings fixed by the first release
- **WHEN** an administrator reads an examination before and after its first result is released at 12:05
- **THEN** the first read has no `first_released_at`, and the second has 12:05

### Requirement: Listing examinations by what they await
The assessment platform SHALL list, on request, only the examinations that await something whose number the request may read, or only the others, where a release is awaited of a closed examination whose candidates read something of their results.

#### Scenario: Examinations that await the staff
- **WHEN** an administrator lists the examinations that await something in an organisation in which an entry of the first waits, a response of the second awaits a mark, the results of the closed third are not released, those of the closed fourth are, and those of the closed fifth are not while its candidates read `nothing`
- **THEN** the first three are returned, each with its number, and the fourth and the fifth when the administrator lists the others

### Requirement: Admission by an invigilator or automatic
An examination SHALL state who admits its entries, `admitted_by`: `invigilator`, by which an invigilator admits each waiting entry (`specs/platform/admission` "Admission"), or `automatic`, by which an entry is admitted as its access code is accepted (`specs/platform/admission` "Automatic admission"). It SHALL be `invigilator` unless the request states another.

#### Scenario: Examination that admits automatically
- **WHEN** an administrator creates an examination with `admitted_by` `automatic`, publishes it, and a candidate enters an access code of it within its window
- **THEN** the entry is `admitted` without having been `waiting`

#### Scenario: Admission not stated
- **WHEN** an invigilator creates an examination without stating its `admitted_by`
- **THEN** the examination is returned with `admitted_by` `invigilator`

### Requirement: Entry numbers
Publishing an examination SHALL give each of its entries a number drawn at random from 1 to 999,999, different from the number of every other entry of the examination, and an entry added to a published examination SHALL receive a number drawn so. An entry's number SHALL NOT change, and SHALL be returned with the entry wherever the entry is read or listed.

#### Scenario: Numbers at publication
- **WHEN** an invigilator adds 200 candidate records to a draft in the order of their names, and publishes the examination
- **THEN** each entry has a number from 1 to 999,999, no two the same, and the numbers taken in the order of the names do not increase throughout

#### Scenario: Entry added after the publication
- **WHEN** an invigilator adds a candidate record to that examination once it is published
- **THEN** the new entry has a number that none of the other 200 has

#### Scenario: Number read with the entry
- **WHEN** a candidate enters the access code of an entry, an invigilator admits it, observes the examination, reads the entry's record and the access codes, the candidate follows the entry, and an administrator reads the results
- **THEN** each answer gives the entry with the number the list of entries gives it

### Requirement: Most entries of an examination
A published examination SHALL have at most 999,999 entries, as many as there are entry numbers. The assessment platform SHALL refuse, with 422 and the code `too_many_entries`, an addition to a published examination that would pass them, which then adds none, a move of an entry to a published examination that has them all, and the publication of a draft that holds more, which stays a draft.

#### Scenario: Last numbers of an examination
- **WHEN** 2 of the numbers of a published examination are left, and an invigilator adds 3 candidate records to it, and then 2 of them
- **THEN** the first request is refused with 422 and `too_many_entries` and adds none, and the second gives the 2 entries the 2 numbers left

### Requirement: Context of an entry
A request with `examinations:write` MAY state, for an entry, values for context variables, of at most 4,096 bytes of JSON and 100 values of JSON counted as those of a request's body, until the examination is closed, refused as "Context the kernel refuses" states. Each attempt the entry starts from then on SHALL take the examination's context values with the entry's in their place for each variable the entry names.

#### Scenario: Subjects a candidate chose
- **WHEN** an entry states `SUBJECTS` as the identifiers `physics` and `biology`, of a test whose test parts `physics`, `chemistry`, and `biology` each have a precondition that `SUBJECTS` holds its identifier, and the candidate starts the attempt
- **THEN** the candidate is presented the test parts `physics` and `biology` and not `chemistry`, under the entry's one access code

#### Scenario: Entry's value over the examination's
- **WHEN** an examination states `"B2"` for `COHORT`, one entry states `"C1"` for it, and both that entry and another start an attempt of a test whose item sets the outcome `GROUP` from `COHORT`
- **THEN** the first attempt's result holds `"C1"` for `GROUP` and the second's `"B2"`

#### Scenario: Context of an entry too long
- **WHEN** a request gives an entry context values of 4,097 bytes of JSON, or 101 values of JSON
- **THEN** the assessment platform refuses with 422, naming the entry's `context_values`

#### Scenario: Variable the test does not declare
- **WHEN** a request gives an entry a value for `SUBJECT`, which neither the examination's test nor an item of it declares
- **THEN** the assessment platform refuses with 422, naming `/context_values/SUBJECT`, and the entry is unchanged

### Requirement: Outcomes candidates read
The outcomes an examination's candidates read SHALL be the outcome variables of single cardinality its test version declares at test level whose `view` names `candidate`, in the order of their declaration, each labelled by its `interpretation`, or by its identifier where it declares none, as entry INT-102 of the interpretation record reads QTI. Of a test version that declares none for `candidate`, the candidates SHALL read `SCORE` alone, labelled in the candidate's locale.

#### Scenario: Section scores of SKD CPNS
- **WHEN** the test version of an examination declares `SCORE`, `TWK`, `TIU`, and `TKP` for the view `candidate`, interpreted as "Total", "Tes Wawasan Kebangsaan", "Tes Intelegensia Umum", and "Tes Karakteristik Pribadi", and `RAW` with no view
- **THEN** its candidates read those four outcomes with those labels, in that order, and not `RAW`

#### Scenario: Test that declares no outcome for candidates
- **WHEN** the test version of an examination declares `SCORE` and `LULUS_PG`, neither with a view
- **THEN** its candidates read `SCORE` alone

### Requirement: Comments of markers shown
An examination SHALL state as `marker_comments_shown` whether its candidates read the comments of their markers (`specs/platform/results` "Comment of a marker"), `false` unless the request states otherwise. It MAY be `true` only where its candidates read anything but `nothing`, and a request with `examinations:write` MAY change it in any state.

#### Scenario: Comments where candidates read nothing
- **WHEN** an administrator creates an examination whose candidates read `nothing`, with `marker_comments_shown` true
- **THEN** the assessment platform refuses with 422, naming `marker_comments_shown`

#### Scenario: Candidates who come to read nothing
- **WHEN** an administrator sets `candidates_read` to `nothing` on a draft examination whose `marker_comments_shown` is true
- **THEN** the assessment platform refuses with 422, naming `candidates_read`, and the examination is as before

#### Scenario: Comments turned off after the release
- **WHEN** an administrator sets `marker_comments_shown` to false on a closed examination, one of whose candidates has read a comment with their released result
- **THEN** the candidate reads the result without the comment

### Requirement: When results are released
An examination SHALL state when its results are released as `results_released`: `by_staff`, by the release of `specs/platform/results` "Release", or `at_completion`, as `specs/platform/results` "Release at completion" states. It SHALL be `by_staff` unless the request states another, and SHALL be `by_staff` in an examination that states a `standardised` cohort score.

#### Scenario: Results released at completion
- **WHEN** an administrator creates an examination whose candidates read `score`, with `results_released` `at_completion`
- **THEN** the examination is returned with `results_released` `at_completion`

#### Scenario: Released at completion with a standardised score
- **WHEN** an administrator creates an examination with `results_released` `at_completion` and a `standardised` cohort score
- **THEN** the assessment platform refuses with 422, naming `results_released`

#### Scenario: Ability released at completion
- **WHEN** an administrator creates an examination with `results_released` `at_completion` and one `irt_2pl` cohort score
- **THEN** the examination is returned with both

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

### Requirement: Rank of an examination
An examination MAY state a `rank`: as `outcomes`, 1 to 5 outcome variables the test version declares at test level, of single cardinality and base type `integer` or `float`, in the order `specs/platform/results` "Rank" compares them, and as `shown_to_candidates` whether its candidates read their rank, which SHALL be false where they read `nothing`. An examination that states none SHALL rank no entry.

#### Scenario: Rank of SKD CPNS
- **WHEN** an administrator states the rank by `SCORE`, `TKP`, `TIU`, and `TWK`, read by the candidates
- **THEN** the examination is returned with that rank, in that order

#### Scenario: Rank by a text outcome
- **WHEN** an administrator states the rank by `LEVEL`, which the test declares of base type `identifier`
- **THEN** the assessment platform refuses with 422, naming `/rank/outcomes/0`

#### Scenario: Six outcomes of a rank
- **WHEN** an administrator states the rank by six outcomes
- **THEN** the assessment platform refuses with 422, naming `/rank/outcomes`

#### Scenario: Rank read where candidates read nothing
- **WHEN** an administrator states a rank read by the candidates of an examination whose candidates read `nothing`
- **THEN** the assessment platform refuses with 422, naming `/rank/shown_to_candidates`

### Requirement: Cancelling offered
An examination SHALL state as `candidates_may_cancel` whether its candidates may cancel a result, as `specs/platform/results` "Cancelling a result" states. It SHALL be `false` unless the request states otherwise, SHALL be `false` in an examination whose candidates read `nothing`, and is set to `true` only with `results:release` (`specs/platform/access` "Write scopes of results and records").

#### Scenario: Cancelling offered
- **WHEN** an administrator creates an examination whose candidates read `score` and may cancel a result
- **THEN** the examination is returned with cancelling offered

#### Scenario: Cancelling where candidates read nothing
- **WHEN** an administrator creates an examination whose candidates read `nothing` and may cancel a result
- **THEN** the assessment platform refuses with 422, naming `candidates_may_cancel`

### Requirement: End that waits for every answer
An examination SHALL state as `end_waits_for_answers` whether the end of its attempts waits until every question is answered, `false` unless the request states otherwise, which publication SHALL give to its delivery (`specs/kernel/deliveries` "End that waits for every answer").

#### Scenario: End that waits for every answer
- **WHEN** a candidate of an examination whose end waits until every question is answered ends the attempt with 2 of 110 questions unanswered
- **THEN** the attempt is still in progress, and is completed once the 2 are answered and the candidate ends it

### Requirement: Time warning minutes
An examination SHALL state as `time_warning_minutes` the minutes, from 1 to 60, before the end of a timed unit at which the player warns the candidate, 5 unless the request states another, which publication SHALL give to its delivery (`specs/kernel/deliveries` "Time warning minutes").

#### Scenario: Warning one minute before the end
- **WHEN** an examination states `time_warning_minutes` 1, and a candidate's test has 1 minute remaining
- **THEN** the player warns the candidate that 1 minute remains, and gave no warning at 5 minutes

#### Scenario: Warning out of range
- **WHEN** an administrator creates an examination with `time_warning_minutes` 61
- **THEN** the assessment platform refuses with 422, naming `time_warning_minutes`

### Requirement: Supports offered as access needs
An examination SHALL return the access needs its `offered_supports` offer, and SHALL take a change of them, as `specs/platform/candidates` "Access needs of a candidate record" and "Change of access needs" say of a candidate record. Stated with `offered_supports`, they SHALL be written into those.

#### Scenario: Supports offered without a document
- **WHEN** an administrator states high contrast and text at 24 points as the supports an examination offers, whose `offered_supports` also offer `braille`
- **THEN** `offered_supports` is a PNP document that offers the three, and the answer names `braille` beside the two

### Requirement: Supports offered to every candidate
An examination MAY state as `offered_supports` a PNP document of at most 8,192 bytes of UTF-8 that only offers supports as options, and SHALL refuse one that activates or prohibits a support or declares additional testing time, naming it. Each attempt SHALL start with the candidate record's PNP document, to which each support the examination's offers is added as an option, with its parameters, unless the candidate's names that support; a change SHALL apply to the attempts started after it.

#### Scenario: Contrast and text size for every candidate
- **WHEN** an examination offers `high-contrast` and `text-appearance` with a `font-size` of 18, and a candidate with no PNP document starts an attempt
- **THEN** the player offers the candidate high contrast and larger text as options, both off when the attempt loads

#### Scenario: Candidate's own document kept
- **WHEN** the same examination is taken by a candidate whose PNP document activates `text-appearance` with a `font-size` of 24 and prohibits `high-contrast`
- **THEN** the candidate's text is shown at 24 points when the attempt loads, and the player offers no high contrast

#### Scenario: Candidate's document of the greatest length
- **WHEN** the same examination is taken by a candidate whose PNP document has 65,536 bytes and names neither support
- **THEN** the attempt starts with the candidate's document alone

#### Scenario: Examination that activates a support
- **WHEN** an administrator states for an examination a PNP document that activates `magnification` at initialisation
- **THEN** the assessment platform refuses with 422, naming `magnification`

#### Scenario: Supports document too long
- **WHEN** an administrator states offered supports of 8,193 bytes
- **THEN** the assessment platform refuses with 422, naming `offered_supports`

#### Scenario: Supports changed during the window
- **WHEN** an administrator adds `high-contrast` to the offered supports at 10:00, while one attempt is in progress that started at 09:00
- **THEN** that attempt offers no high contrast, and an attempt started at 10:05 offers it

### Requirement: No break offered to everyone
The assessment platform SHALL refuse with 422, naming `breaks`, an examination whose `offered_supports` gives `breaks`, so that a candidate's own PNP document alone grants them.

#### Scenario: Breaks among the supports offered
- **WHEN** an administrator states for an examination a PNP document whose `environment` gives `breaks` as true
- **THEN** the assessment platform refuses with 422, naming `breaks`

### Requirement: Limit of breaks of an examination
An examination MAY state `break_minutes`, from 0 to 1,440, which SHALL be the `break_seconds` of its delivery (`specs/kernel/deliveries` "Breaks of a delivery limited"): how long the breaks of one attempt may take together, for the candidates whose PNP document names `breaks`. It SHALL NOT change once the examination is published.

#### Scenario: Ten minutes of breaks
- **WHEN** an examination that states `break_minutes` 10 is published
- **THEN** the kernel returns its delivery with `break_seconds` 600

#### Scenario: Limit changed after the publication
- **WHEN** an administrator changes the `break_minutes` of a published examination
- **THEN** the assessment platform refuses with 409, and the limit stays

### Requirement: Breaks that do not fit before the end
Before a publication, the assessment platform SHALL tell staff how many entries' candidates are granted breaks where the examination states an `ends_at`, and the maximum time of the test, or of its test parts together, with the candidate's additional time and `break_minutes`, counted from `closes_at`, ends after it, or no `break_minutes` is stated. It SHALL give the latest of those ends, and neither candidate nor need, and SHALL publish all the same once staff confirm.

#### Scenario: End too early for the breaks
- **WHEN** an examination closes admission at 09:00, ends at 11:00, holds a test of 120 minutes, and states `break_minutes` 15, and one of its 30 candidates is granted breaks
- **THEN** staff are told before the publication that 1 entry may not finish before 11:00, and that it would by 11:15

#### Scenario: End late enough
- **WHEN** the same examination ends at 11:15
- **THEN** staff are told nothing of breaks

#### Scenario: Time of the test parts
- **WHEN** the same examination holds a test that states no time limit itself, and two test parts of 60 minutes each, and ends at 11:00
- **THEN** staff are told that 1 entry would finish by 11:15

#### Scenario: Breaks without a limit
- **WHEN** the same examination states no `break_minutes`
- **THEN** staff are told that 1 entry may not finish before the end, and no time by which it would

### Requirement: Cohort scoring settings
An examination MAY state as `cohort_scores` cohort scores of `specs/platform/cohort-scoring`, as many as its test declares outcomes `externalMachine`, each of which SHALL have its `method`, `standardised` or `irt_2pl`, the `mean` and `standard_deviation` of its scale, each of at most 2 decimals and the second greater than 0, and its `target`: a test outcome that the test version declares `externalMachine`, of single cardinality and base type `float`, which no other of its cohort scores targets.

#### Scenario: Standardised score of a subtest
- **WHEN** an administrator states a cohort score `standardised` from `PU_RAW` with the mean 500 and the standard deviation 100, written to the test outcome `PU_STD`, which the test declares `externalMachine`
- **THEN** the examination is returned with that cohort score

#### Scenario: Scale of three decimals
- **WHEN** an administrator states a cohort score with the standard deviation 68.625
- **THEN** the assessment platform refuses with 422, naming its `standard_deviation`

#### Scenario: Two scores of one outcome
- **WHEN** an administrator states two cohort scores, from `PU_RAW` and from `PPU_RAW`, both written to `PU_STD`
- **THEN** the assessment platform refuses with 422, naming the `target` of the second

#### Scenario: Target that is not externally scored
- **WHEN** an administrator states a cohort score written to the test outcome `SCORE`, which outcome processing sets
- **THEN** the assessment platform refuses with 422, naming `/cohort_scores/0/target`

#### Scenario: Twenty-one cohort scores
- **WHEN** an administrator states 21 cohort scores
- **THEN** the assessment platform refuses with 422, naming `/cohort_scores`

### Requirement: Cohort scores that a request leaves out
An examination created without `cohort_scores` SHALL hold those that the template of its test states (`specs/platform/test-templates` "Cohort scores of a template"), and none where its test was not made from a template.

#### Scenario: Examination of an imported test
- **WHEN** a coordinator creates an examination of an imported test without `cohort_scores`
- **THEN** the examination is returned with none

### Requirement: Test outcomes scored outside the kernel
The assessment platform SHALL refuse to publish an examination whose test declares a test outcome `human` or `externalMachine` that none of its cohort scores targets, and any change of `cohort_scores` that would leave one so, with 422 naming the outcome, since nothing else would score it. An outcome `externalMachine` of a test with an adaptive section SHALL be accepted, since the section's CAT engine can set it (`specs/platform/results` "Outcome a CAT engine left out").

#### Scenario: Test outcome no cohort score targets
- **WHEN** an administrator publishes an examination whose test declares the test outcome `PK_STD` `externalMachine`, and whose one cohort score targets `PU_STD`
- **THEN** the assessment platform refuses with 422, naming `PK_STD`, and the examination is still a draft

#### Scenario: Ability a CAT engine reports
- **WHEN** an administrator publishes an examination without cohort scores, whose test has an adaptive section and declares the test outcome `THETA` `externalMachine`
- **THEN** the examination is published

#### Scenario: Human outcome of an adaptive test
- **WHEN** an administrator publishes an examination whose test has an adaptive section and declares the test outcome `INTERVIEW` `human`
- **THEN** the assessment platform refuses with 422, naming `INTERVIEW`

### Requirement: Sources of a cohort score
A `standardised` cohort score SHALL name as `source` a test outcome of single cardinality and base type `integer` or `float`. An `irt_2pl` one SHALL name as `discrimination` and `difficulty` the identifiers of the two item outcome variables whose default values carry each item's parameters. Either MAY name as `items_of` a test part or section, which bounds the attempts it covers and the items an ability uses, the whole test otherwise.

#### Scenario: Ability over one subject
- **WHEN** an administrator states an `irt_2pl` cohort score with the `discrimination` `IRT_A`, the `difficulty` `IRT_B`, and `items_of` the test part `math`
- **THEN** the examination is returned with that cohort score

#### Scenario: Part the test does not hold
- **WHEN** an administrator states an `irt_2pl` cohort score with `items_of` `physics`, and the test holds no test part or section `physics`
- **THEN** the assessment platform refuses with 422, naming `/cohort_scores/0/items_of`

### Requirement: Score board setting
An examination SHALL state as `score_board` whether its score board (`specs/platform/score-board`) is on, `false` unless the request states otherwise. It MAY be on only in an examination whose results are released `at_completion` and whose candidates read anything but `nothing`, and is turned on or off only with `results:release` (`specs/platform/access` "Write scopes of results and records").

#### Scenario: Board of an examination whose candidates read nothing
- **WHEN** an administrator turns on the score board of an examination whose results are released `at_completion` and whose candidates read `nothing`
- **THEN** the assessment platform refuses with 422, naming `score_board`

#### Scenario: Board not stated
- **WHEN** an invigilator creates an examination without stating its score board
- **THEN** the examination is returned with its score board off

#### Scenario: Board of results released by staff
- **WHEN** an administrator turns on the score board of an examination whose results are released `by_staff`
- **THEN** the assessment platform refuses with 422, naming `score_board`

### Requirement: Score board turned on before the publication
A score board SHALL be turned on only while its examination is a draft, so that every candidate is told of it before Start (`specs/platform/candidate-interface` "Score board told to the candidate"), and MAY be turned off in any state.

#### Scenario: Board turned on before the publication
- **WHEN** an administrator turns on the score board of a draft examination whose results are released `at_completion` and whose candidates read `score`, and publishes it at 09:00
- **THEN** the examination is returned with its score board on, and the board's address answers from 09:00 without signing in

#### Scenario: Board turned on after the publication
- **WHEN** an administrator turns on the score board of a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_published`, and the board is off

#### Scenario: Board turned on after the close
- **WHEN** an administrator turns on the score board of a closed examination
- **THEN** the assessment platform refuses with 409 and the code `examination_closed`, and the board is off

### Requirement: Refused cohort scores in the list
With each examination it lists, and with one read alone, the assessment platform SHALL return to a request with `results:read` the code of its last cohort score computation where that was refused (`specs/platform/cohort-scoring` "Last computation reported").

#### Scenario: Cohort scores refused
- **WHEN** an administrator lists the examinations, one of which is closed with a last cohort score computation refused with `score_out_of_range`
- **THEN** that examination is returned with `score_out_of_range`, and the others with no code

### Requirement: When solutions are shown
An examination whose candidates read `score_responses_and_solutions` SHALL state as `solutions_shown` when they read the solutions and the explanations: `at_close`, for every candidate from the close, or `at_completion`, for each candidate as their result is released. It SHALL be `at_close` unless the request states another, SHALL be refused, naming it, in an examination whose candidates read no solutions, and is set to `at_completion` only with `results:release`.

#### Scenario: Solutions as each result is released
- **WHEN** a staff member creates an examination whose results are released `at_completion`, whose candidates read `score_responses_and_solutions`, and whose `solutions_shown` is `at_completion`
- **THEN** the examination is created with those settings

#### Scenario: Solutions where candidates read none
- **WHEN** an administrator creates an examination whose candidates read `score` and whose `solutions_shown` is `at_close`
- **THEN** the assessment platform refuses with 422, naming `solutions_shown`

### Requirement: Solutions at completion alone
An examination whose `solutions_shown` is `at_completion` SHALL have its results released `at_completion`, an attempt limit of 1, no rank, and its score board off, so that no candidate takes the items again, or is ranked or shown, after reading their solutions; a request that would break this SHALL be refused with 422, naming the member it sets.

#### Scenario: Solutions at completion with a release by staff
- **WHEN** a request creates an examination whose results are released `by_staff` and whose `solutions_shown` is `at_completion`
- **THEN** the assessment platform refuses it with 422 and the code `invalid_request`, naming `solutions_shown`

#### Scenario: Solutions at completion with a second attempt
- **WHEN** an administrator creates an examination whose `solutions_shown` is `at_completion` and whose attempt limit is 2
- **THEN** the assessment platform refuses with 422, naming `solutions_shown`

#### Scenario: Rank stated after solutions at completion
- **WHEN** an administrator states a rank for an examination whose `solutions_shown` is `at_completion`
- **THEN** the assessment platform refuses with 422, naming `rank`

### Requirement: Additional time of an entry
An entry SHALL be able to state additional seconds for each timed unit of the examination's test, which the assessment platform SHALL give the kernel when the entry's attempt starts (`specs/kernel/accommodations` "Additional time for each timed unit"). It SHALL refuse with 422, naming `/additional_seconds/<unit>`, a unit the test does not hold, when a request gives it, and, naming the entry, when the examination is published.

#### Scenario: Accommodation of PPPK
- **WHEN** a staff member gives an entry 1,800 additional seconds for the part `P1` and 300 for `P2`, and its candidate starts
- **THEN** the candidate has 150 minutes for `P1` and 15 for `P2`

#### Scenario: Unit the test does not hold
- **WHEN** a staff member gives an entry 300 additional seconds for `P3`, which the examination's test does not hold
- **THEN** the assessment platform refuses with 422, naming `/additional_seconds/P3`, and the entry is unchanged

#### Scenario: Unit gone from a changed test
- **WHEN** an entry of a draft gives additional seconds to `P1`, the draft's test version is changed to one without `P1`, and the draft is published
- **THEN** the assessment platform refuses with 422, naming `/entries/<entry>/additional_seconds/P1`, and the examination is still a draft

### Requirement: Additional time changed before the start
A request with `examinations:write` SHALL change an entry's additional time while no attempt of the entry has started or is being started, and SHALL be refused with 409 and `attempt_started` otherwise; a start that fails SHALL let it be changed at once, and one given up within 60 seconds.

#### Scenario: After the start
- **WHEN** a staff member changes the additional time of an entry whose attempt has started
- **THEN** the assessment platform refuses it with 409 and the code `attempt_started`

#### Scenario: Change during the start
- **WHEN** a staff member changes the additional time of an admitted entry while the kernel starts its attempt
- **THEN** the assessment platform refuses it with 409 and the code `attempt_started`, and the attempt has the time the entry gave before

#### Scenario: Start that fails
- **WHEN** the kernel fails the start of an entry, and a staff member then changes its additional time
- **THEN** the change is made

#### Scenario: Start given up
- **WHEN** a start of an entry is given up while the kernel is asked, and a staff member changes its additional time 60 seconds after it began
- **THEN** the change is made

### Requirement: Answers final when chosen
An examination SHALL state as `answers_final_when_chosen` whether the first option a candidate chooses in a question of one choice is their final answer, `false` unless the request states otherwise, which publication SHALL give to its delivery (`specs/kernel/deliveries` "Answers final when chosen").

#### Scenario: Answer final in EPS-TOPIK
- **WHEN** a candidate of an examination whose answers are final when chosen confirms the option B of question 3, and then chooses C
- **THEN** question 3 keeps the answer B

### Requirement: Schedule of test parts
An examination MAY state as `part_schedule` the time each test part of its test opens and closes, which publication SHALL give to its delivery (`specs/kernel/deliveries` "Schedule of test parts"), and which SHALL be refused with 422, naming the member, where the kernel would refuse it. A request SHALL change it, and its delivery's, until an attempt of the examination starts, and SHALL be refused after with 409 and the code `attempt_started`.

#### Scenario: Subtests of SIMAK UI
- **WHEN** an examination schedules the part `math` from 08:30 to 09:25 WIB and `english` from 09:25 to 09:55 WIB, and a candidate admitted at 09:30 starts
- **THEN** the candidate begins at the first question of `english` with 25 minutes left, and `math` is ended without an answer

#### Scenario: Schedule changed after a start
- **WHEN** an administrator changes the `part_schedule` of a published examination one attempt of which has started
- **THEN** the assessment platform refuses with 409 and the code `attempt_started`, and the delivery keeps its schedule

#### Scenario: Schedule of a part the test does not hold
- **WHEN** an administrator schedules the part `physics`, which the examination's test does not hold
- **THEN** the assessment platform refuses with 422, naming `/part_schedule/0/test_part`

### Requirement: Exposure limit
An examination MAY state as `exposure_limit_percent` a whole number from 1 to 99, which publication SHALL give to its delivery (`specs/kernel/deliveries` "Exposure limit"), and the assessment platform SHALL refuse another value with 422, naming `exposure_limit_percent`.

#### Scenario: Two candidates of one examination
- **WHEN** an examination whose test selects 4 of 10 items in its one section states `exposure_limit_percent` 40, and its first two candidates start
- **THEN** the two attempts present no item in common

#### Scenario: Exposure limit out of range
- **WHEN** an administrator creates an examination with `exposure_limit_percent` 0
- **THEN** the assessment platform refuses with 422, naming `exposure_limit_percent`

### Requirement: Cut of a rank
A rank MAY state a `cut` (`specs/platform/results` "Cut by rank"): `places`, a whole number from 1 to 1,000,000; `multiple`, from 1 to 100 with at most 2 decimals; `label`, 1 to 200 characters naming the programme's rule, none a control character; and optionally `eligible`, a test outcome of single cardinality and base type `boolean` that a result holds true to be within the cut. The assessment platform SHALL refuse another value of each with 422, naming it.

#### Scenario: Cut of Seleksi Kedinasan
- **WHEN** an administrator states a rank by `SCORE`, `TKP`, `TIU`, and `TWK` with the cut of 120 places, the multiple 3, the label "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13", and `eligible` `LULUS_PG`
- **THEN** the examination is returned with that rank and cut

#### Scenario: Multiple of three decimals
- **WHEN** an administrator states a cut with the multiple 1.125
- **THEN** the assessment platform refuses with 422, naming `/rank/cut/multiple`

#### Scenario: Eligibility by a number
- **WHEN** an administrator states a cut whose `eligible` is `SCORE`, which the test declares of base type `float`
- **THEN** the assessment platform refuses with 422, naming `/rank/cut/eligible`

### Requirement: Start code setting
An examination MAY state as `start_code_minutes` the period, from 5 to 120 minutes, at which its start code changes, by which its candidates start only with a code that a coordinator releases and an invigilator announces (`specs/platform/admission` "Start with a start code"). An examination that states none SHALL ask its candidates for no start code. It SHALL change only while the examination is a draft.

#### Scenario: Start code of an examination
- **WHEN** an administrator creates an examination whose start code changes every 15 minutes
- **THEN** the examination is returned with `start_code_minutes` 15

#### Scenario: Period out of range
- **WHEN** an administrator creates an examination with `start_code_minutes` 4
- **THEN** the assessment platform refuses with 422, naming `start_code_minutes`

### Requirement: Device check setting
An examination SHALL state as `device_check` what its candidates check before Start (`specs/platform/candidate-interface` "Device check before Start"): `none`, `sound`, or `sound_and_microphone`, `none` unless the request states another.

#### Scenario: Check of a test with spoken answers
- **WHEN** an administrator creates an examination with `device_check` `sound_and_microphone`
- **THEN** the examination is returned with that check

### Requirement: Room of an entry
An entry SHALL hold the room of 1 to 100 characters that a request with `examinations:write` gives it until the close, or none, and the entry's slip (`specs/platform/staff-interface/examinations` "Access codes are handed out"), the invigilation screen, and the attendance list of `specs/platform/invigilation` "Attendance list" SHALL show it.

#### Scenario: Room on the slip
- **WHEN** an invigilator gives an entry the room "Lab 2" and prints the examination's slips
- **THEN** the slip of that entry shows "Lab 2"

#### Scenario: Room of 101 characters
- **WHEN** a request gives an entry a room of 101 characters
- **THEN** the assessment platform refuses with 422, naming `room`

### Requirement: Room given within the assignments
A staff session whose staff member is an invigilator or a coordinator, and no administrator, SHALL change the room of an entry only where one of their assignments covers the entry (`specs/platform/access` "Assignments of a staff member"), and SHALL give a new entry no room or one they are assigned to, refusing another request with 403 and the code `not_assigned`, so that no one gives themselves the photo and access code of an entry by its room.

#### Scenario: Entry taken into another room
- **WHEN** the invigilator assigned to "Lab 2" gives an entry of "Lab 3" the room "Lab 2"
- **THEN** the assessment platform refuses with 403 and the code `not_assigned`, and the entry stays in "Lab 3"

#### Scenario: Candidate sent to another room
- **WHEN** the invigilator assigned to "Lab 2" gives an entry of "Lab 2" the room "Lab 3"
- **THEN** the entry is in "Lab 3"

### Requirement: Moving an entry to another examination
A request with `examinations:write` SHALL move an entry to another examination of the organisation, with a reason of 1 to 500 characters: in one step, it SHALL withdraw the entry as "Withdrawing an entry" does, and add to the other examination an entry of the same candidate record that has made no attempt, with its own number and, once published, its own access code. Both entries' records (`specs/platform/invigilation` "Record of an entry") SHALL hold the move, its reason, and its actor.

#### Scenario: Candidate moved to the make-up examination
- **WHEN** an invigilator moves the entry of a candidate whose computer failed for 50 minutes of a 90-minute examination, and whose attempt was completed, to the make-up examination of the next Friday, with the reason "Power cut in Lab 2, 09:10 to 10:00"
- **THEN** the first entry is withdrawn with its attempt, which is neither released, ranked, nor reported, the make-up examination has an entry of the candidate that has made no attempt and has an access code, and both records hold the move with that reason

### Requirement: Moving an entry whose attempt is open
A move of an entry whose attempt is open SHALL complete that attempt with the responses saved so far, and the entry's record and the report of its examination (`specs/platform/invigilation`) SHALL hold the move and no termination, so that a candidate taken ill goes to the make-up examination without the measure for misconduct ("Terminating an attempt").

#### Scenario: Candidate taken ill
- **WHEN** a candidate is taken ill at 09:20, 30 minutes into a 90-minute examination, and the invigilator moves their entry, whose attempt is in progress, to the make-up examination with the reason "Taken ill, 09:20"
- **THEN** the attempt is completed and withdrawn with the entry, the report of the examination lists the move and no termination, and the make-up examination has an entry of the candidate that has made no attempt

### Requirement: Record of a move
A move SHALL belong to the entry moved, with its reason, its actor, its time, and the other examination with its title as it was then, and SHALL remain when the entry it added, or that examination, is deleted. The attempt it completed SHALL be read as terminated nowhere. From that deletion on, the entry SHALL be reinstated or moved again as one never moved.

#### Scenario: Make-up examination deleted
- **WHEN** an invigilator moves an entry whose attempt is in progress to a make-up draft with the reason "Taken ill, 09:20", and deletes that draft
- **THEN** the entry's record lists the move, with that reason and the draft's title, and no termination, and no audit record says that the attempt was terminated

#### Scenario: Entry moved again
- **WHEN** the invigilator then reinstates the entry, moves it to another make-up examination, and closes the first
- **THEN** the report lists the entry once, moved to the other make-up examination, and both moves in their order

### Requirement: Move through a kernel failure
Where the kernel cannot be reached at a move of an entry whose attempt is open, the move SHALL stand, and the assessment platform SHALL ask the kernel to complete the attempt as background work until it does.

#### Scenario: Kernel unreachable at the move
- **WHEN** an invigilator moves an entry whose attempt is in progress while the kernel accepts no connection, which it accepts again 2 minutes later
- **THEN** the entry is withdrawn and the make-up examination has an entry of the candidate at once, and the attempt is completed once the kernel is reachable again

### Requirement: Move refused
A move SHALL be refused, changing nothing, where the withdrawal would be for a cause other than an open attempt, with 409 and the code `entry_moved` where the entry was moved already, with 409 and the code `examination_closed` where the other examination is closed, and with 409 and the code `entry_exists` where the candidate record has an entry in it.

#### Scenario: Entry waiting to be moved
- **WHEN** an invigilator moves an entry that waits for admission with no attempt
- **THEN** the assessment platform refuses with 409 and the code `entry_waiting`, and the other examination gains no entry

#### Scenario: Candidate already in the other examination
- **WHEN** an invigilator moves an entry whose attempt is in progress to an examination in which its candidate record has an entry
- **THEN** the assessment platform refuses with 409 and the code `entry_exists`, the attempt is still in progress, and the entry is not withdrawn

#### Scenario: Entry moved twice
- **WHEN** an invigilator moves an entry that was moved to the make-up examination to another examination
- **THEN** the assessment platform refuses with 409 and the code `entry_moved`, and the other examination gains no entry

### Requirement: Reading an entry
A request with `examinations:read` SHALL read one entry of an examination as a list of its entries gives it ("Listing examinations and entries"), within the assignments of `specs/platform/access` "Operations within the assignments", and SHALL be answered with 404 for an entry of another organisation, as for one that does not exist.

#### Scenario: Entry read alone
- **WHEN** an invigilator reads one entry of an examination
- **THEN** the entry is returned as the list of the examination's entries gives it, with its candidate's name and reference

#### Scenario: Entry of another organisation
- **WHEN** an administrator of another organisation reads the same entry
- **THEN** the assessment platform refuses with 404 and the code `not_found`

#### Scenario: Entry read outside the assignments
- **WHEN** the invigilator assigned to "Lab 2" reads an entry of "Lab 3", and one of "Lab 2"
- **THEN** the first is refused with 403 and the code `not_assigned`, and the second is returned

### Requirement: Items listed for linking
An examination SHALL list as `linking_items` the QTI identifiers, up to 1,000, of the items it shares with other examinations on purpose, none unless the request states them, set only while it is a draft and only by a request that also has `content:read`.

#### Scenario: Linking items listed by an invigilator
- **WHEN** a staff member holding only the invigilator role lists linking items for a draft
- **THEN** the assessment platform refuses with 403 and names `content:read`

### Requirement: Items shared with another examination
With an examination read alone, the assessment platform SHALL return, for each other examination of the organisation, published or closed, whose test version can present an item of the same QTI identifier as this examination's, whatever its test, the number of those items that this examination does not list for linking, and their QTI identifiers only to a request that also has `content:read`. How often a delivery presents each item is bounded apart (`specs/kernel/deliveries` "Exposure limit").

#### Scenario: Morning and afternoon examinations
- **WHEN** an administrator reads the draft of the afternoon examination, whose version of the test "UTBK" shares 6 items with the published morning examination's version, 4 of them listed as linking items
- **THEN** the draft is returned naming the morning examination with 2 shared items, and their identifiers

#### Scenario: Shared items read by an invigilator
- **WHEN** a staff member holding only the invigilator role reads the same draft
- **THEN** it names the morning examination with 2 shared items, and no item identifier

#### Scenario: Examinations of different tests
- **WHEN** an administrator reads an examination of the test "Tryout 3" that can present 3 items which a published examination of the test "Tryout 2" can present too
- **THEN** it names the examination of "Tryout 2" with 3 shared items
