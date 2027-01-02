# platform/entries Specification

## Purpose

Defines an entry, the place of one candidate in one examination: its number and its access code, the context values, additional time, and room of its own, and its withdrawal, its reinstatement, and its move to another examination.

## Requirements

### Requirement: Entries
An entry SHALL place one candidate record in one examination, at most once. The assessment platform SHALL add entries to a draft or a published examination for the candidate records a request names, and an entry added to a published examination SHALL receive its number and access code when it is added, which the answer SHALL disclose once, to a request that "Disclosing access codes" gives the code, so that a candidate added on the day is handed their code without a download of every other.

#### Scenario: Candidate added twice
- **WHEN** an invigilator adds a candidate record to an examination that already has an entry for it
- **THEN** the examination still has one entry for that candidate record

#### Scenario: Withdrawn candidate added again
- **WHEN** an invigilator adds two candidate records entered already, the entry of one of which is withdrawn
- **THEN** neither is entered again, and the answer says that the entry of 1 candidate is withdrawn, which it stays

#### Scenario: Candidate added on the day
- **WHEN** an invigilator adds a candidate record to a published examination, and repeats the request with its idempotency key
- **THEN** the answer holds the new entry's number and access code, which the entry page accepts, and the answer to the repeat holds no access code

### Requirement: Entries from a group
Adding a group to an examination SHALL create an entry for each candidate record that belongs to the group at that moment, and a later change to the group SHALL leave the examination's entries as they are.

#### Scenario: Member added after the group was entered
- **WHEN** an invigilator adds the group "Year 12" of 30 candidate records to an examination, and a thirty-first candidate record then joins "Year 12"
- **THEN** the examination has 30 entries

#### Scenario: Member erased as the group is entered
- **WHEN** an invigilator adds a group of 2 candidate records to an examination while one of the 2 is being erased
- **THEN** the examination has an entry for the other alone, and the request is accepted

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
An access code SHALL be 12 characters of the 32-symbol alphabet of digits and capital letters without `I`, `L`, `O`, and `U`, chosen at random and unique among the entries of the installation. The assessment platform SHALL read a code a candidate types without regard to case, spaces, hyphens, or characters that show nothing, taking `I` and `L` as `1` and `O` as `0`.

#### Scenario: Code typed in lower case with hyphens
- **WHEN** the entry's access code is `7K3M9QX2T4HW` and the candidate types `7k3m-9qx2-t4hw`
- **THEN** the assessment platform reads it as that entry's access code

#### Scenario: Letter O typed for zero
- **WHEN** the entry's access code is `0A1B2C3D4E5F` and the candidate types `OAIB2C3D4E5F`
- **THEN** the assessment platform reads it as that entry's access code

### Requirement: Disclosing access codes
The assessment platform SHALL return the access codes of a published examination, each with its entry's number and the link that enters with it (`specs/platform/candidate-interface` "Access code in the address"), a page at a time, to a request with `entries:write` and to no other, with the candidate's name, reference, and the names of their groups where it also has `candidates:read`. Every other answer that discloses a code SHALL hold its link too.

#### Scenario: List for the examination room
- **WHEN** an invigilator reads the access codes of an examination with 30 entries
- **THEN** there are 30, each with an entry number, a reference, a name, an access code, and the link that enters with it

#### Scenario: List without candidate records
- **WHEN** a platform credential with `entries:write` and without `candidates:read` reads the access codes of that examination
- **THEN** there are 30, each with an entry number, an access code, and its link, and no name, reference, or groups

#### Scenario: Codes of the classes of a school
- **WHEN** an invigilator reads the access codes of an examination whose candidates are Budi, in the groups "XI IPA 2" and "Olimpiade", and Citra, in none
- **THEN** the code of Budi holds "Olimpiade" and "XI IPA 2", and that of Citra an empty list of groups

#### Scenario: Link of a new code
- **WHEN** an invigilator adds a candidate record to a published examination, and then replaces the access code of the entry
- **THEN** each answer holds the code and the link that enters with it

#### Scenario: Access codes a page at a time
- **WHEN** an invigilator reads the access codes of an examination with 5 entries with a `limit` of 2, and follows the cursors
- **THEN** the pages hold 2, 2, and 1 codes, each entry's once

#### Scenario: Entry read without the scope
- **WHEN** a platform credential with only `examinations:read` retrieves an entry
- **THEN** the response holds no access code

### Requirement: Entry and code of one reference
The assessment platform SHALL limit, on request, the list of an examination's entries and its access codes to the one candidate of a reference, whose case counts, so that a system that enters its customers by their numbers there keeps neither the entry nor the code. A request for it without `candidates:read` SHALL be refused with 403 and the code `missing_scope`.

#### Scenario: Link of one buyer
- **WHEN** the credential of a shop reads the access codes of an examination limited to the reference `customer-1`, which has entries for `customer-1`, `Customer-1`, and `customer-10`
- **THEN** the code of `customer-1` alone is returned, with its link

#### Scenario: Entry of one buyer whose money was returned
- **WHEN** the entry of `customer-1` is withdrawn, and the shop reads the codes and then the entries of that reference
- **THEN** no code is returned, and the one entry, `withdrawn`, whose identifier its reinstatement takes

#### Scenario: Reference without candidate records
- **WHEN** a platform credential with `entries:write` and `examinations:read`, and without `candidates:read`, limits either list to a reference
- **THEN** the assessment platform refuses with 403 and the code `missing_scope`, naming `candidates:read`

### Requirement: Replacing an access code
The assessment platform SHALL issue a new access code to an entry of a published or a closed examination on request, and SHALL from then refuse the earlier one. It SHALL also end every entry token of the entry but that of the browser that has an open attempt. An entry that was waiting SHALL then be `admitted` with an open attempt; otherwise it SHALL be `absent`, or `completed` when it has completed an attempt, as SHALL one that was admitted with none open.

#### Scenario: Code seen by another candidate
- **WHEN** an invigilator replaces the access code of an entry
- **THEN** the earlier code is refused as an unknown code and the new one is accepted

#### Scenario: Another candidate who is in with the code
- **WHEN** another candidate has entered the access code of an entry, and waits, or is admitted and has not started, and an invigilator replaces the code
- **THEN** the entry token of the other candidate reads that it was replaced, and starts no attempt, and the entry is `absent` until its candidate enters the new code

#### Scenario: Code replaced after the close
- **WHEN** an examination is closed, another candidate reads the released result of an entry with its access code, and an invigilator replaces the code
- **THEN** the other candidate reads the result no longer, and the new code reads it

#### Scenario: Code replaced during the attempt
- **WHEN** an invigilator replaces the access code of an entry whose attempt is open
- **THEN** its candidate goes on in the attempt, and enters on another device with the new code alone

#### Scenario: Another candidate let in with the code during the attempt
- **WHEN** another candidate enters the access code of an entry whose attempt is open, which admits them automatically or has them wait, and an invigilator replaces the code
- **THEN** the entry token of the other candidate reads that it was replaced, and takes no attempt, and the entry is `admitted`

### Requirement: Somebody else who has started with the code
Where a request to replace an access code says that somebody else than its candidate writes with it, the assessment platform SHALL end the entry token of the browser that has the open attempt as well, and have the kernel refuse that browser. The attempt SHALL stay open with its answers and its time, and whoever enters with the new code SHALL go on in it. The list of an examination's access codes SHALL say of each whether an attempt is open.

#### Scenario: Somebody else who writes with the code
- **WHEN** another person has entered an access code and started the attempt, and an invigilator replaces the code and says so
- **THEN** the other person reads and saves nothing more, and their entry token reads that it was replaced, and the candidate who enters the new code and is admitted goes on in the same attempt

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
A request with `entries:write` MAY state, for an entry, values for context variables, of at most 4,096 bytes of JSON and 100 values of JSON counted as those of a request's body, until "Settings changed before the start" ends it, refused as `specs/platform/attempt-settings` "Context the kernel refuses" states. Each attempt the entry starts SHALL take the examination's context values with the entry's in their place for each variable the entry names.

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
An entry SHALL be able to state additional seconds for each timed unit of the examination's test, which the assessment platform SHALL give the kernel when the entry's attempt starts (`specs/kernel/accommodations` "Additional time for each timed unit"). It SHALL refuse with 422, naming `/additional_seconds/<unit>`, a unit the test does not hold, and the test, a part, or a section without a time limit, when a request gives it, and, naming the entry, at the publication.

#### Scenario: Accommodation of PPPK
- **WHEN** a staff member gives an entry 1,800 additional seconds for the part `P1` and 300 for `P2`, and its candidate starts
- **THEN** the candidate has 150 minutes for `P1` and 15 for `P2`

#### Scenario: Unit the test does not hold
- **WHEN** a staff member gives an entry 300 additional seconds for `P3`, which the examination's test does not hold
- **THEN** the assessment platform refuses with 422, naming `/additional_seconds/P3`, and the entry is unchanged

#### Scenario: Section without a time limit
- **WHEN** a staff member gives an entry 600 additional seconds for the section `S1`, which has no time limit, of a test that has one of 3,600 seconds as a whole
- **THEN** the assessment platform refuses with 422, naming `/additional_seconds/S1`, and takes the same seconds for the test

#### Scenario: Unit gone from a changed test
- **WHEN** an entry of a draft gives additional seconds to `P1`, the draft's test version is changed to one without `P1`, and the draft is published
- **THEN** the assessment platform refuses with 422, naming `/entries/<entry>/additional_seconds/P1`, and the examination is still a draft

### Requirement: Additional times of a candidate record
To a request with `examinations:read` the assessment platform SHALL list each entry of a candidate record that states additional seconds, with its examination and those seconds, since they stand in place of the time its PNP document adds. The list SHALL leave out an entry that is withdrawn, one that has made an attempt, one of a closed examination, and, for a staff member whom assignments bind, one that none of theirs covers.

#### Scenario: Time of their own in one of two examinations
- **WHEN** a candidate record has an entry in each of two examinations, of which one gives it 600 additional seconds for `P1`, and an invigilator lists its additional times
- **THEN** the list holds that examination alone, by its title, with the entry and its 600 seconds for `P1`

#### Scenario: Time of their own that no start takes any more
- **WHEN** each of three entries of a candidate record states additional seconds, and one is withdrawn, one has made its attempt, and the examination of the third is closed
- **THEN** the list of its additional times is empty

#### Scenario: Time of their own in a room of others
- **WHEN** an invigilator assigned to "Lab 2" lists the additional times of a candidate who has them in "Lab 2" of one examination and in "Lab 3" of another
- **THEN** the list holds the first alone

### Requirement: Ends before the additional time of a candidate record
To a request with `candidates:read`, that list SHALL also hold each such entry that may lose additional time or breaks at the `ends_at` of its examination (`specs/platform/attempt-settings` "Time that does not fit before the end"), and SHALL give that `ends_at` with it. Where the kernel does not describe the test within 1 second, an entry with either that can still start SHALL be listed as one that may.

#### Scenario: End before the time of a published examination is over
- **WHEN** a published examination closes admission at 09:00, ends at 11:00, and holds a test of 120 minutes, a candidate entered in it is given half as much time again, and the end is then moved to 12:00
- **THEN** the list of the record names the examination with 11:00, and then no longer

#### Scenario: End before a test that is not described
- **WHEN** the kernel does not answer, and a candidate with half as much time again is entered in an examination that states an `ends_at`, and in one that states none
- **THEN** the list names the first alone, with its `ends_at`

#### Scenario: Need told to who may read the candidate record alone
- **WHEN** a staff member whose one role is Results lists the additional times of that candidate
- **THEN** no examination is listed for its `ends_at`

### Requirement: Settings changed before the start
A request with `entries:write` SHALL change an entry's additional time and its context values while no attempt of the entry has started or is being started, and SHALL be refused with 409 and `attempt_started` otherwise. After a start that the kernel did not answer, which counts as given up 60 seconds after it began, the assessment platform SHALL ask the kernel whether it holds the attempt before it changes them.

#### Scenario: After the start
- **WHEN** a staff member changes the additional time, and then the parts chosen, of an entry whose attempt has started
- **THEN** the assessment platform refuses each with 409 and the code `attempt_started`

#### Scenario: Change during the start
- **WHEN** a staff member changes the additional time of an admitted entry while the kernel starts its attempt
- **THEN** the assessment platform refuses it with 409 and the code `attempt_started`, and the attempt has the time the entry gave before

#### Scenario: Start that fails
- **WHEN** the kernel fails the start of an entry, and a staff member then changes its additional time
- **THEN** the change is made

#### Scenario: Start given up
- **WHEN** a start of an entry is given up while the kernel is asked, and a staff member changes its additional time 60 seconds after it began
- **THEN** the change is made

#### Scenario: Start whose answer is lost
- **WHEN** the kernel starts the attempt of an entry, its answer is lost, and a staff member changes the additional time of the entry, and then gives it another value for a context variable with a list
- **THEN** the first is refused with 409 and the code `attempt_started`, the second with 422, and the candidate goes on in an attempt with the time the entry gave

### Requirement: Score from elsewhere
A request with `results:write` SHALL give an entry a score that its test needs from elsewhere (`specs/platform/access` "What a test needs of each candidate"), before its attempt, during it, or after it: a number of the type and in the range that the test declares, from 0 where it declares a maximum alone, or none, for a candidate without one. The assessment platform SHALL refuse any other value with 422 and any other outcome with 404, and SHALL show the scores of an entry to whoever reads it.

#### Scenario: Score of an earlier stage given before the test
- **WHEN** an administrator gives an entry of a draft 398 for `SKD`, which its test needs from 0 to 550, and then the same number again
- **THEN** an invigilator reads 398 for `SKD` in the entry, and the audit trail holds one `outcome.supply` that names it

#### Scenario: Score above its range
- **WHEN** an administrator gives an entry 4,000 for `SKD`
- **THEN** the assessment platform refuses with 422, naming `value`, and the entry holds no score

#### Scenario: Score below 0
- **WHEN** an administrator gives an entry -5 for `SKD`, of which its test declares the maximum 550 alone
- **THEN** the assessment platform refuses it as not from 0 to 550

#### Scenario: Outcome that the test computes
- **WHEN** an administrator gives an entry 90 for `SCORE`, which its test computes
- **THEN** the assessment platform refuses with 404

#### Scenario: Score that the test needs no more
- **WHEN** an entry of a draft holds 398 for `SKD`, the draft is given another test, which needs no such score, and is published
- **THEN** the assessment platform refuses with 422, naming `/entries/<entry>/outcomes/SKD`, and the examination is still a draft

### Requirement: Result with the scores from elsewhere
The result of a completed attempt SHALL be computed with the scores from elsewhere that its entry holds: as the attempt ends, before a result released then is read, and again when one of them changes, by the request that changes it or, where the kernel does not answer, once it answers again. When the kernel takes an earlier score after a later one, the later SHALL stand. A result whose entry holds no such score SHALL await it, and one whose candidate has none SHALL be final without it.

#### Scenario: Final score over two stages
- **WHEN** an entry holds 400 for `SKD`, its test computes `NILAI_AKHIR` as 40 parts of `SKD` over 550 and 60 of `SCORE` over 500, and its candidate ends with `SCORE` 25 in an examination that releases each result as its attempt ends
- **THEN** the candidate reads 32.091 for `NILAI_AKHIR` in the final result

#### Scenario: Score that arrives after the test
- **WHEN** the candidate of an entry without a score for `SKD` ends their attempt, and an administrator gives the entry 350 an hour later
- **THEN** the result awaits `SKD` until then, and is final with 28.455 for `NILAI_AKHIR` in the answer to the next request for it

#### Scenario: Candidate who has no such score
- **WHEN** the attempt of an entry without a score for `SKD` is completed, and an administrator states that its candidate has none
- **THEN** the result is final, and holds no value for `NILAI_AKHIR`

#### Scenario: Kernel gone as the score is given
- **WHEN** an administrator gives the entry of a completed attempt 350 for `SKD` while the kernel does not answer
- **THEN** the entry holds 350, and the result is final within 5 minutes of the kernel answering again

#### Scenario: Score put right as the attempt ends
- **WHEN** an administrator gives an entry 450 for `SKD` in the place of 400, while the end of its attempt sends the kernel 400
- **THEN** the result holds 35.727 for `NILAI_AKHIR`, which is computed with 450, within 1 minute of that end

#### Scenario: Earlier score that the kernel takes last
- **WHEN** an administrator gives the entry of a completed attempt 350 for `SKD` and then 450, and the kernel takes the 350 after the 450
- **THEN** the result holds 35.727 for `NILAI_AKHIR` within 1 minute

### Requirement: Score that a result does not hold yet
From the moment an entry with a completed attempt is given a score from elsewhere until that attempt's result is computed with it, the result SHALL await it, with the status `awaiting_outcome` and a value of no test outcome, and SHALL be neither ranked nor issued as a report, nor released by staff. The cohort scores that rest on it SHALL count no more from that moment either (`specs/platform/cohort-scoring` "Cohort scores that count no more").

#### Scenario: Score put right before a release
- **WHEN** the final result of an entry holds 28.455 for `NILAI_AKHIR`, computed with 350 for `SKD`, an administrator gives 450, and before the kernel has taken it reads the result and its row in the export, and releases the results
- **THEN** both hold `awaiting_outcome` and no score, the release names the entry with `result_not_final`, and once the kernel has taken the 450, the result is `final` with 35.727 and can be released

#### Scenario: Score put right after its report
- **WHEN** a ranked entry with a score report is given another score, and the kernel's log tells of the revised result before the kernel answers the request that gave the score
- **THEN** until that answer the entry has no rank and no issued report, and within 60 seconds after it a rank, and a report that holds the new final score

### Requirement: Each score from elsewhere kept
An entry SHALL keep each score from elsewhere that a request gave it, with who gave it, when, and why where the request said so, and its record (`specs/platform/invigilation` "Record of an entry") SHALL list them. A score that another entry takes along ("What is taken along") SHALL be kept there too, with who gave it, when, and why, and the title of the examination it came from. They SHALL go with the entry.

#### Scenario: Score given twice before the attempt
- **WHEN** an administrator gives an entry 350 for `SKD`, and a colleague's list then gives it 450 with the reason "Objection 14 upheld"
- **THEN** the record of the entry lists both, each with its time and who gave it, the second with the reason

#### Scenario: Score taken along by a move
- **WHEN** an administrator gives an entry 350 for `SKD`, and then 398 with the reason "Objection 14 upheld", and the entry is moved to an examination of the same test
- **THEN** the record of the entry added lists the 398 alone, with its time, who gave it, the reason, and the title of the first examination

### Requirement: Score changed after the release
A request that replaces a score from elsewhere that an entry whose results are released holds SHALL state its reason, of 1 to 2,000 characters, and SHALL be refused with 422 naming `reason` otherwise. The first score of such an entry, whose result awaited it, needs none.

#### Scenario: Score put right after the release
- **WHEN** the released result of an entry holds 28.455 for `NILAI_AKHIR`, computed with 350 for `SKD`, and an administrator gives 450, first without a reason and then with "Mistyped"
- **THEN** the first is refused, naming `reason`, and after the second the candidate reads 35.727

### Requirement: List of candidates
A request with `entries:write` and `candidates:write` SHALL give an examination a list of 1 to 1,000 candidates, each once, by their reference. The assessment platform SHALL enter each who is not entered, creating the candidate record of a reference without one, and SHALL give the entry the room, the values of context variables, and the scores from elsewhere that the list states, as a change of that entry alone would. What the list leaves out stays as it is.

#### Scenario: List of those who passed the earlier stage
- **WHEN** an administrator gives an examination without entries a list of P001, P002, and P003, each with a name, the room "Saturday", and a score for `SKD`, where P001 alone has a candidate record, and then the same list again
- **THEN** the examination has 3 entries with those rooms and scores, 2 candidate records are created, the audit trail holds each score given, and the second list changes nothing

#### Scenario: New candidate in two lists at once
- **WHEN** two examinations are each given a list of P001, who has no candidate record, with a name, at the same moment
- **THEN** both lists are taken, and P001 has one candidate record, and an entry in each examination

#### Scenario: Score alone
- **WHEN** a list gives P002, whose entry holds the room "Saturday" and 377 for `SKD`, the score 387 and nothing else
- **THEN** the entry holds 387 and the room "Saturday"

#### Scenario: List with a score without the scope
- **WHEN** an invigilator gives a list in which one candidate has a score
- **THEN** the assessment platform refuses with 403, naming `results:write`, and enters nobody

#### Scenario: List after the close
- **WHEN** a closed examination is given a list with a score for P001, who is entered, and then one with P009, who is not
- **THEN** the first is taken, and the second is refused with 409 and the code `examination_closed`

### Requirement: List refused whole
The assessment platform SHALL refuse a list with 422, naming the place of each fault, and change nothing, when it names a reference twice, a candidate by another name than their candidate record holds, or one without a candidate record by none; and when a room, a value of a context variable, or a score is one that a change of the entry would be refused for.

#### Scenario: Two scores that the test does not take
- **WHEN** a list gives for `SKD`, which takes 0 to 550, 4,000 to P001, 377 to P002, and the text "many" to P003
- **THEN** the assessment platform refuses it, naming `/candidates/0/outcomes/SKD` and `/candidates/2/outcomes/SKD`, and enters nobody

#### Scenario: Candidate named twice
- **WHEN** a list names P001 first and third
- **THEN** the assessment platform refuses it, naming `/candidates/2/reference`, and enters nobody

#### Scenario: Number of somebody else
- **WHEN** a list names P001 "Budi Santoso", whose candidate record holds "Ani Wijaya", and P004, who has no candidate record, without a name
- **THEN** the assessment platform refuses it, naming `/candidates/0/name` and `/candidates/1/name`, and the record keeps its name

#### Scenario: Parts of a candidate who has started
- **WHEN** a list gives an entry whose attempt has started another value for `CHOSEN_PARTS`
- **THEN** the assessment platform refuses it, naming `/candidates/0/context_values`

### Requirement: Test changed as an entry is given a value
A change of an entry, a score from elsewhere, and a list of candidates SHALL be refused with 409 and the code `examination_changed`, changing nothing, where the examination was given another test, or other cohort scores, after their values were checked against it, so that no entry holds a value that its test does not take.

#### Scenario: Another test as an entry is changed
- **WHEN** a staff member gives an entry of a draft additional seconds for `P1`, and the draft is given another version of its test before they are recorded
- **THEN** the assessment platform refuses with 409 and the code `examination_changed`, and the entry states none

#### Scenario: Another test as a list is taken
- **WHEN** a list gives P001 and P002 the subjects they chose, and the draft is given another version of its test before the list is taken
- **THEN** the assessment platform refuses with 409 and the code `examination_changed`, and enters nobody

#### Scenario: Cohort score stated as a score is given
- **WHEN** an administrator gives an entry 400 for `SKD`, and another makes `SKD` the target of a cohort score before it is recorded
- **THEN** the assessment platform refuses with 409 and the code `examination_changed`, and the entry holds no score

### Requirement: What a list would change
On request, the assessment platform SHALL answer what a list would do, and change nothing: how many candidates it would enter and register, how many of its rows change nothing, how many name a withdrawn entry, which stays withdrawn, how many released results it changes, and, of each entry it changes, its room, values, and scores as they are now.

#### Scenario: Two corrected scores among three
- **WHEN** an administrator asks what a list would change that gives P001 398, P002 387, and P003 366 for `SKD`, of whose entries the first holds 398, the second 377, and the third none
- **THEN** the answer says that 1 row changes nothing, that P002 has 377, and that P003 has no score, and the entries hold what they held

#### Scenario: Somebody withdrawn in the list
- **WHEN** a list names P001, whose entry was withdrawn, and P004, who is not entered
- **THEN** P004 alone is entered, the entry of P001 is still withdrawn, and the answer says that 1 row names a withdrawn entry

### Requirement: List taken as it was looked at
The answer to what a list would change SHALL carry the entity tag of what it found of each candidate: that they were not entered, or the room, values, and scores of their entry. The list sent with that tag as `If-Match` SHALL be refused whole, with 412 and `precondition_failed`, where it finds otherwise, unless it changes nothing. A list without `If-Match` replaces what is there.

#### Scenario: Score corrected since a list was looked at
- **WHEN** an administrator asks what a list would change that gives P001, who holds 350 for `SKD`, the same 350, and P002 387, a colleague then corrects P001 to 450, and the administrator sends the list with the `If-Match` of the answer
- **THEN** the assessment platform refuses with 412 and `precondition_failed`, P001 holds 450, and P002 what they held

#### Scenario: List sent again after a lost answer
- **WHEN** a list that was looked at is taken, and is sent again with the same `If-Match`
- **THEN** the second answer says that every row changes nothing

### Requirement: Released scores changed by a list
A list that replaces a score from elsewhere of entries whose results are released SHALL state one reason for all of them, of 1 to 2,000 characters, and SHALL be refused with 422 naming `reason` otherwise. The assessment platform SHALL compute the results of the entries it changes again within 1 minute, or within 5 minutes of the kernel's answering again.

#### Scenario: Corrected list after the release
- **WHEN** an administrator gives a list that replaces 350 by 450 for `SKD`, of an entry whose released result holds 28.455 for `NILAI_AKHIR`, first without a reason and then with "Corrected list of the first stage"
- **THEN** the first is refused, naming `reason`, and within 1 minute of the second the candidate reads 35.727

### Requirement: Entries without a score
A list of an examination's entries SHALL hold, on request, only those that are not withdrawn and hold no score for a given test outcome.

#### Scenario: Who still lacks the score of the earlier stage
- **WHEN** staff list the entries of an examination that lack `SKD`, of which one holds 398, one goes without a score, one holds nothing, and one that holds nothing is withdrawn
- **THEN** the list holds the third alone

### Requirement: Entries of who did not take another examination
A list of an examination's entries SHALL hold, on request, only those of candidates whose entry in a given other examination is `absent` or `refused` and covered by the reader's assignments (`specs/platform/assignments`), so that staff see who of the absent was entered in a make-up examination before.

#### Scenario: Two of the absent in a make-up examination
- **WHEN** a make-up examination has three entries, of a candidate who completed the first and of two who never came to it, one of them in its "Lab 2" and one in its "Lab 3", and an administrator lists those who were absent from the first, and then an invigilator assigned to "Lab 2" there
- **THEN** the administrator is given the two, and the invigilator the one of "Lab 2"

### Requirement: Room of an entry
An entry SHALL hold the room of 1 to 100 characters that a request with `entries:write` gives it until the close, or none, and the entry's slip (`specs/platform/staff-interface/examinations` "Access codes are handed out"), the invigilation screen, and the attendance list of `specs/platform/invigilation` "Attendance list" SHALL show it.

#### Scenario: Room on the slip
- **WHEN** an invigilator gives an entry the room "Lab 2" and prints the examination's slips
- **THEN** the slip of that entry shows "Lab 2"

#### Scenario: Room of 101 characters
- **WHEN** a request gives an entry a room of 101 characters
- **THEN** the assessment platform refuses with 422, naming `room`

### Requirement: Rooms given to many at once
Until the close, a request with `entries:write` SHALL give entries of one room, or of none, other rooms: to each as many as it says, in the order they were entered, but none withdrawn, with an attempt, or whose start is under way. It SHALL be made on the examination as it was read, as a change is, and answered with how many it gave a room and how many stay. An access code SHALL stay good. Where fewer can be given one, it SHALL be refused with 409 and the code `too_few_entries`, giving none.

#### Scenario: Session cancelled
- **WHEN** an administrator gives 174 entries of "Bandung 2", 2 of whose 176 have an attempt, the room "Bandung 1"
- **THEN** the answer is that 174 changed and 2 stay, and the access code of one of the 174 is accepted in the hours of "Bandung 1"

#### Scenario: Sixty candidates in three rooms
- **WHEN** an administrator gives 25 of 60 entries without a room "Lab 1", 25 "Lab 2", and 5 "Lab 3"
- **THEN** the first 25 entered are in "Lab 1", the next 25 in "Lab 2", and the next 5 in "Lab 3", and the answer is that 55 changed and 5 stay

#### Scenario: Two who divide the same candidates
- **WHEN** two administrators each give the same 60 entries without a room, 20 to each of three rooms, at the same moment
- **THEN** one is answered that 60 changed, the other is refused with 409 and the code `too_few_entries`, and each room has 20

#### Scenario: Room renamed by a colleague meanwhile
- **WHEN** an administrator reads an examination, a colleague renames its "Lab 1" "Lab 1A", and the administrator gives 20 entries the room "Lab 1", with the `ETag` read as `If-Match`
- **THEN** the request is refused with 412 and the code `precondition_failed`, and no entry is in "Lab 1"

#### Scenario: Closed as the rooms change
- **WHEN** an invigilator gives the entries of a room another while the examination is being closed
- **THEN** the assessment platform refuses with 409 and the code `examination_closed`, and each entry has the room it had

### Requirement: Examination that is being closed
From when its close is asked for until the assessment platform knows what came of it, an examination SHALL take no candidate, by themselves, in a list, or by a move, and no change of an entry's room, context, or additional time: the assessment platform SHALL refuse these as it does once it is closed, with 409 and the code `examination_closed`, changing nothing. An entry of it SHALL still be moved to another examination.

#### Scenario: Moved into an examination being closed
- **WHEN** the close of an examination is answered 503, as the kernel fails before it has terminated each attempt, and an invigilator moves an entry of another examination, whose attempt is in progress, to it
- **THEN** the assessment platform refuses with 409 and the code `examination_closed`, the attempt is still in progress, and the examination is closed later with the entries it had

#### Scenario: List given to an examination being closed
- **WHEN** an examination whose close waits for the kernel to terminate its attempts is given a list with a candidate who has no candidate record
- **THEN** the assessment platform refuses with 409 and the code `examination_closed`, and enters and registers nobody

#### Scenario: Moved out of an examination being closed
- **WHEN** an invigilator moves an entry of an examination whose close waits so, and whose attempt is in progress, to a make-up examination
- **THEN** the entry is withdrawn, and the make-up examination has an entry of the candidate

### Requirement: Deleting an entry of a draft
The assessment platform SHALL delete an entry of a draft on request, after which the candidate record can be entered again, and SHALL refuse to delete an entry of a published or a closed examination. One that names as `If-Match` the `ETag` of the entry as its client read it SHALL be refused, with 412 and `precondition_failed`, once a colleague has changed the entry or given it a score.

#### Scenario: Wrong candidate entered
- **WHEN** an invigilator deletes the entry of a candidate from a draft, and then adds the candidate again
- **THEN** the draft has no entry of the candidate after the first, and one after the second

#### Scenario: Published meanwhile
- **WHEN** an invigilator deletes an entry of an examination that a colleague has published
- **THEN** the assessment platform refuses with 409 and the code `examination_published`, and the entry's access code still works

#### Scenario: Entry changed since it was read
- **WHEN** an invigilator reads an entry of a draft, a colleague gives it the room "Lab 2", and the invigilator deletes it with the `If-Match` of the `ETag` read
- **THEN** the assessment platform refuses with 412 and `precondition_failed`, and the entry is in "Lab 2"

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

### Requirement: Withdrawing a withdrawn entry
A request to withdraw an entry that is withdrawn SHALL change nothing. It SHALL be refused with 409: with the code `entry_moved` where the reinstatement would be, and otherwise with `entry_withdrawn` where it gives another reason than the one that is kept.

#### Scenario: Withdrawn twice for different reasons
- **WHEN** an invigilator withdraws an entry with the reason "Telephone found", repeats it, and a colleague then withdraws it with the reason "Another person sat it"
- **THEN** the repetition is answered as the first request, the assessment platform refuses the colleague's with 409 and the code `entry_withdrawn`, and the entry keeps the first reason

#### Scenario: Withdrawn after a colleague's move
- **WHEN** an invigilator withdraws an entry that a colleague has just moved to the make-up examination
- **THEN** the assessment platform refuses with 409 and the code `entry_moved`

### Requirement: Reinstating an entry
The assessment platform SHALL reinstate a withdrawn entry on request, after the close as "Withdrawal after the close" states. One moved to another examination it SHALL refuse with 409 and the code `entry_moved` while the entry there, the last where it was moved on, is not withdrawn. The entry SHALL be `completed` where it has made an attempt, and otherwise `absent`, also where it was `refused`, with its access code, which is accepted again, and its attempts with their results.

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
From the close, released or not, the assessment platform SHALL withdraw and reinstate an entry at a request with `results:release` that gives a reason of 1 to 500 characters; until then at one with `entries:write`, which may give one. It SHALL refuse with 409 and the code `examination_changed` a request the close overtakes.

#### Scenario: Cheating found in a recording
- **WHEN** a staff member with `results:release` and without `entries:write` withdraws, a week after the release, the first of three ranked entries with the reason "Another person in the recording of 09:14"
- **THEN** the second is ranked 1 of 2, and within 60 seconds the public page of the first one's score report says that it is withdrawn, and shows neither the name nor a score

#### Scenario: Reason left out
- **WHEN** an entry of a closed examination is withdrawn with no reason
- **THEN** the assessment platform refuses with 422 and `invalid_request`, naming `/reason`, and the entry is not withdrawn

#### Scenario: Withdrawn by who held the examination
- **WHEN** an invigilator, who has `entries:write` and not `results:release`, withdraws an entry of a closed examination
- **THEN** the assessment platform refuses with 403 and names `results:release`

#### Scenario: Suspicion refuted
- **WHEN** the entry is reinstated with the reason "Identity confirmed on 14 May"
- **THEN** it is ranked 1 of 3 again, its candidate reads the released result with the same access code, and a score report is issued under another number

#### Scenario: Closed as the withdrawal arrives
- **WHEN** an invigilator withdraws an entry while a colleague's close of the examination commits
- **THEN** the assessment platform refuses with 409 and the code `examination_changed`, and the entry is not withdrawn

### Requirement: Record of a withdrawal
Each withdrawal and reinstatement SHALL be kept with its reason, if it has one, its actor, and its time, which the result of each attempt of the entry, the record of the entry, and the report of the examination give. No event, audit record, public page, or table of results SHALL hold the reason, and no answer to a candidate but the copy of what is held about them (`specs/platform/candidates`).

#### Scenario: Who took a result away
- **WHEN** an administrator reads the result of an attempt whose entry a colleague withdrew after the close and reinstated a day later
- **THEN** it lists both, each with its reason, its time, and the colleague, and says that the entry is not withdrawn

#### Scenario: Report signed before the withdrawal
- **WHEN** an entry is withdrawn after the invigilator signed the report of the examination
- **THEN** the report lists the withdrawal with its reason, and gives the signature as one of a report changed since

### Requirement: Moving an entry to another examination
A request with `entries:write` SHALL move an entry to another examination of the organisation, with a reason of 1 to 500 characters: in one step, it SHALL withdraw the entry as "Withdrawing an entry" does, and add to the other examination an entry of the same candidate record that has made no attempt, with its own number and, once published, its own access code. Both entries' records (`specs/platform/invigilation` "Record of an entry") SHALL hold the move, its reason, and its actor.

#### Scenario: Candidate moved to the make-up examination
- **WHEN** an invigilator moves the entry of a candidate whose computer failed for 50 minutes of a 90-minute examination, and whose attempt was completed, to the make-up examination of the next Friday, with the reason "Power cut in Lab 2, 09:10 to 10:00"
- **THEN** the first entry is withdrawn with its attempt, which is neither released, ranked, nor reported, the make-up examination has an entry of the candidate that has made no attempt and has an access code, and both records hold the move with that reason

### Requirement: Room of a moved candidate
A move SHALL enter the candidate in the room of the other examination that the request names, or in none, as adding an entry does, so that whoever invigilates that room finds them (`specs/platform/assignments` "Room given within the assignments").

#### Scenario: Candidate moved to a room
- **WHEN** an invigilator assigned to "Lab 2" alone of the make-up examination moves a candidate to it naming the room "Lab 3", and then naming "Lab 2"
- **THEN** the assessment platform refuses the first with 403 and the code `not_assigned`, moving nobody, and enters the candidate in "Lab 2" for the second, whose answer holds the new access code

### Requirement: What is taken along
An entry added by a move SHALL state the additional time, the values of context variables, and the scores from elsewhere of the entry moved, but for those that the test there does not take, which the answer SHALL name. What the candidate record holds, such as its accommodations, applies to both and SHALL NOT be written into either; time given to an attempt under way stays with it. Where the kernel does not answer what the other test takes, the move SHALL be refused, changing nothing.

#### Scenario: Time and values taken along by a move
- **WHEN** an entry that states 1,800 additional seconds for the part `P1` of 7,200 seconds, and `"C1"` for `COHORT`, is moved to the make-up examination of the same test, and its candidate starts there
- **THEN** the entry added states both, and the candidate has 9,000 seconds for `P1`

#### Scenario: Test without the time limits of the other
- **WHEN** an entry that states additional seconds for `P1` and `P2`, and `"C1"` for `COHORT`, is moved to an examination whose test declares `COHORT` and limits no time
- **THEN** the entry added states `"C1"` for `COHORT` and no additional time, and the answer names `/additional_seconds/P1` and `/additional_seconds/P2`

#### Scenario: Other test that cannot be read
- **WHEN** an entry that states additional seconds is moved to an examination of another test while the kernel accepts no connection
- **THEN** the assessment platform refuses with 503, and the entry is not withdrawn

### Requirement: Entered as in another examination
A request that enters candidate records MAY name another examination: each entry added SHALL then state what the entry there of the same candidate record does, as "What is taken along" says. The answer SHALL name each value left out with how many entries state it, and that of a preview SHALL do so with nobody entered. Whoever does not see one of those entries SHALL be refused with 403 and `not_assigned` (`specs/platform/assignments` "Operations within the assignments").

#### Scenario: Absent entered with the score of the earlier stage
- **WHEN** the entry of an absent candidate holds 398 for `SKD`, and an administrator enters the candidate in the make-up examination of the same test, as in the first, and then again
- **THEN** the entry added holds 398, and the second request adds nobody

#### Scenario: Told before anybody is entered
- **WHEN** an entry states additional seconds for `P1` and `P2`, and a staff member asks for a preview of entering its candidate, as in that examination, in one whose test limits no time
- **THEN** the answer names `/additional_seconds/P1` and `/additional_seconds/P2`, each with 1 entry, and the other examination has no entry

#### Scenario: Earlier examination a draft whose test was changed
- **WHEN** an entry of a draft states additional seconds for `P1`, the draft is given a version of its test without a time limit, and a staff member enters its candidate, as in the draft, in a published examination of that version
- **THEN** the entry added states no additional seconds, the answer names `/additional_seconds/P1`, and its candidate starts

#### Scenario: Entry in the room of somebody else
- **WHEN** an invigilator of the room "Lab 2" enters a candidate there as in an examination in which the candidate sits in "Lab 3"
- **THEN** the assessment platform refuses with 403 and the code `not_assigned`, and enters nobody

### Requirement: Moving an entry whose attempt is open
A move of an entry whose attempt is open (`specs/platform/access` "Write scope of entries") SHALL complete that attempt with the responses saved so far, and the entry's record and the report of its examination (`specs/platform/invigilation`) SHALL hold the move and no termination, so that a candidate taken ill goes to the make-up examination without the measure for misconduct ("Terminating an attempt").

#### Scenario: Candidate taken ill
- **WHEN** a candidate is taken ill at 09:20, 30 minutes into a 90-minute examination, and the invigilator moves their entry, whose attempt is in progress, to the make-up examination with the reason "Taken ill, 09:20"
- **THEN** the attempt is completed and withdrawn with the entry, the report of the examination lists the move and no termination, and the make-up examination has an entry of the candidate that has made no attempt

### Requirement: Move of an entry as it was read
A move SHALL name the attempt that the entry had when it was read, or none, and whether it was open. Where the candidate has begun or ended an attempt since, it SHALL be refused with 409 and the code `attempt_changed`, changing nothing, so that no result is withdrawn that whoever moves the entry has not seen.

#### Scenario: Candidate who ends the test before the move
- **WHEN** an invigilator reads an entry whose attempt is open, its candidate ends the test, and the invigilator moves the entry as it was read, and then as it stands
- **THEN** the assessment platform refuses the first with 409 and the code `attempt_changed`, the entry stays `completed`, and the other examination gains no entry; the second withdraws the entry with its attempt

#### Scenario: Candidate who begins before the move
- **WHEN** an invigilator reads an entry that has made no attempt, its candidate starts one, and the invigilator moves the entry as it was read
- **THEN** the assessment platform refuses with 409 and the code `attempt_changed`, and the attempt is still in progress

#### Scenario: Move that names no attempt
- **WHEN** a request to move an entry states neither its attempt nor whether that is open
- **THEN** the assessment platform refuses with 422, naming `/attempt` and `/attempt_open`

### Requirement: Move refused
A move SHALL be refused, changing nothing, where the withdrawal would be for a cause other than an open attempt or an earlier withdrawal, with 409 and the code `entry_moved` where its reinstatement would be, with 409 and the code `examination_closed` where either examination is closed, and with 409 and the code `entry_exists` where the candidate record has an entry in it.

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
A move SHALL belong to the entry moved, with its reason, its actor, its time, and the other examination with its title as it was then, and SHALL remain when the entry it added, or that examination, is deleted. The attempt it completed SHALL be read as terminated nowhere. Once the entry it added is deleted, or withdrawn by no further move, the entry moved SHALL be reinstated or moved again as one never moved.

#### Scenario: Make-up examination deleted
- **WHEN** an invigilator moves an entry whose attempt is in progress to a make-up draft with the reason "Taken ill, 09:20", and deletes that draft
- **THEN** the entry's record lists the move, with that reason and the draft's title, and no termination, and no audit record says that the attempt was terminated

#### Scenario: Entry moved again
- **WHEN** the invigilator then reinstates the entry, moves it to another make-up examination, and closes the first
- **THEN** the report lists the entry once, moved to the other make-up examination, and both moves in their order

#### Scenario: Moved to the wrong examination
- **WHEN** an invigilator moves an entry to the wrong one of two published make-up examinations, withdraws the entry added there, and moves the first entry to the right one
- **THEN** the candidate has one entry that is not withdrawn, in the right one, whose title the refusal of the first entry's access code gives
