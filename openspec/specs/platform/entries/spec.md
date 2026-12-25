# platform/entries Specification

## Purpose

Defines an entry, the place of one candidate in one examination: its number and its access code, the context values, additional time, and room of its own, and its withdrawal, its reinstatement, and its move to another examination.

## Requirements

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

### Requirement: Reading an entry
A request with `examinations:read` SHALL read one entry of an examination as a list of its entries gives it (`specs/platform/examinations` "Listing examinations and entries"), within the assignments of `specs/platform/assignments` "Operations within the assignments", and SHALL be answered with 404 for an entry of another organisation, as for one that does not exist.

#### Scenario: Entry read alone
- **WHEN** an invigilator reads one entry of an examination
- **THEN** the entry is returned as the list of the examination's entries gives it, with its candidate's name and reference

#### Scenario: Entry of another organisation
- **WHEN** an administrator of another organisation reads the same entry
- **THEN** the assessment platform refuses with 404 and the code `not_found`

#### Scenario: Entry read outside the assignments
- **WHEN** the invigilator assigned to "Lab 2" reads an entry of "Lab 3", and one of "Lab 2"
- **THEN** the first is refused with 403 and the code `not_assigned`, and the second is returned

### Requirement: Context of an entry
A request with `examinations:write` MAY state, for an entry, values for context variables, of at most 4,096 bytes of JSON and 100 values of JSON counted as those of a request's body, until the examination is closed, refused as `specs/platform/attempt-settings` "Context the kernel refuses" states. Each attempt the entry starts from then on SHALL take the examination's context values with the entry's in their place for each variable the entry names.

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

### Requirement: Room of an entry
An entry SHALL hold the room of 1 to 100 characters that a request with `examinations:write` gives it until the close, or none, and the entry's slip (`specs/platform/staff-interface/examinations` "Access codes are handed out"), the invigilation screen, and the attendance list of `specs/platform/invigilation` "Attendance list" SHALL show it.

#### Scenario: Room on the slip
- **WHEN** an invigilator gives an entry the room "Lab 2" and prints the examination's slips
- **THEN** the slip of that entry shows "Lab 2"

#### Scenario: Room of 101 characters
- **WHEN** a request gives an entry a room of 101 characters
- **THEN** the assessment platform refuses with 422, naming `room`

### Requirement: Another room for everyone of one
Until the close, a request with `examinations:write` SHALL give every entry of a room another, but one that has an attempt or whose start is under way, and SHALL be answered with how many it gave it to and how many stay. An access code SHALL stay good, and the hours of the other room SHALL be the entry's.

#### Scenario: Session cancelled
- **WHEN** an administrator gives everyone of "Bandung 2", 2 of whose 176 entries have an attempt, the room "Bandung 1"
- **THEN** the answer is that 174 changed and 2 stay, and the access code of one of the 174 is accepted in the hours of "Bandung 1"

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

### Requirement: Moving an entry to another examination
A request with `examinations:write` SHALL move an entry to another examination of the organisation, with a reason of 1 to 500 characters: in one step, it SHALL withdraw the entry as "Withdrawing an entry" does, and add to the other examination an entry of the same candidate record that has made no attempt, with its own number and, once published, its own access code. Both entries' records (`specs/platform/invigilation` "Record of an entry") SHALL hold the move, its reason, and its actor.

#### Scenario: Candidate moved to the make-up examination
- **WHEN** an invigilator moves the entry of a candidate whose computer failed for 50 minutes of a 90-minute examination, and whose attempt was completed, to the make-up examination of the next Friday, with the reason "Power cut in Lab 2, 09:10 to 10:00"
- **THEN** the first entry is withdrawn with its attempt, which is neither released, ranked, nor reported, the make-up examination has an entry of the candidate that has made no attempt and has an access code, and both records hold the move with that reason

### Requirement: Room of a moved candidate
A move SHALL enter the candidate in the room of the other examination that the request names, or in none, as adding an entry does, so that whoever invigilates that room finds them (`specs/platform/assignments` "Room given within the assignments").

#### Scenario: Candidate moved to a room
- **WHEN** an invigilator assigned to "Lab 2" alone of the make-up examination moves a candidate to it naming the room "Lab 3", and then naming "Lab 2"
- **THEN** the assessment platform refuses the first with 403 and the code `not_assigned`, moving nobody, and enters the candidate in "Lab 2" for the second, whose answer holds the new access code

### Requirement: Moving an entry whose attempt is open
A move of an entry whose attempt is open SHALL complete that attempt with the responses saved so far, and the entry's record and the report of its examination (`specs/platform/invigilation`) SHALL hold the move and no termination, so that a candidate taken ill goes to the make-up examination without the measure for misconduct ("Terminating an attempt").

#### Scenario: Candidate taken ill
- **WHEN** a candidate is taken ill at 09:20, 30 minutes into a 90-minute examination, and the invigilator moves their entry, whose attempt is in progress, to the make-up examination with the reason "Taken ill, 09:20"
- **THEN** the attempt is completed and withdrawn with the entry, the report of the examination lists the move and no termination, and the make-up examination has an entry of the candidate that has made no attempt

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

### Requirement: Move through a kernel failure
Where the kernel cannot be reached at a move of an entry whose attempt is open, the move SHALL stand, and the assessment platform SHALL ask the kernel to complete the attempt as background work until it does.

#### Scenario: Kernel unreachable at the move
- **WHEN** an invigilator moves an entry whose attempt is in progress while the kernel accepts no connection, which it accepts again 2 minutes later
- **THEN** the entry is withdrawn and the make-up examination has an entry of the candidate at once, and the attempt is completed once the kernel is reachable again

### Requirement: Record of a move
A move SHALL belong to the entry moved, with its reason, its actor, its time, and the other examination with its title as it was then, and SHALL remain when the entry it added, or that examination, is deleted. The attempt it completed SHALL be read as terminated nowhere. From that deletion on, the entry SHALL be reinstated or moved again as one never moved.

#### Scenario: Make-up examination deleted
- **WHEN** an invigilator moves an entry whose attempt is in progress to a make-up draft with the reason "Taken ill, 09:20", and deletes that draft
- **THEN** the entry's record lists the move, with that reason and the draft's title, and no termination, and no audit record says that the attempt was terminated

#### Scenario: Entry moved again
- **WHEN** the invigilator then reinstates the entry, moves it to another make-up examination, and closes the first
- **THEN** the report lists the entry once, moved to the other make-up examination, and both moves in their order
