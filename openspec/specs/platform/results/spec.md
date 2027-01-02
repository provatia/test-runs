# platform/results Specification

## Purpose

Defines how staff read the results of an examination and of a candidate, how a score from outside the test is given, and the export of the results.

## Requirements

### Requirement: Results of an examination
The assessment platform SHALL return to a request with `results:read`, for each attempt of an examination, the candidate's name and reference, the attempt's number, when it started and completed, its status, `in_progress`, `awaiting_rescoring`, `awaiting_marking`, `awaiting_cohort_scores` while it awaits cohort scores alone, `awaiting_outcome`, `final`, or `cancelled`, the test's outcomes with their maxima, when the entry's results were released, and the entry's rank (`specs/platform/ranks`).

#### Scenario: One essay not marked
- **WHEN** an examination has 30 completed attempts of which 29 are fully scored and 1 awaits a mark
- **THEN** 29 attempts are returned with the status `final` and their `SCORE`, and 1 with `awaiting_marking`

#### Scenario: Awaiting cohort scores
- **WHEN** an examination with one cohort score has 30 completed attempts, all machine scored, before its cohort scores are computed
- **THEN** the 30 attempts are returned with the status `awaiting_cohort_scores`

#### Scenario: Cancelled result among the results
- **WHEN** a candidate of an examination of 30 completed attempts cancels their result
- **THEN** that attempt is returned with the status `cancelled` and its outcomes, and the other 29 with their own status

### Requirement: Results found by name
The results of an examination SHALL be listed a page of entries at a time, filterable by the start of the candidate's name or reference, compared without regard to case.

#### Scenario: Result found by name or reference
- **WHEN** a request lists the results of an examination of "Candidate 1", `2027-0001`, "Candidate 2", `2027-0002`, and "Candidate 3", `2027-0003`, limited to those starting with `2027-0002`, and then to those starting with "candidate 3"
- **THEN** the results of `2027-0002` alone are returned, and then those of `2027-0003` alone

### Requirement: Results of a withdrawn entry
The results of an examination and of a candidate record, the result of an attempt, and the export SHALL hold the attempts of a withdrawn entry with their outcomes, and SHALL say that it is withdrawn. The result of an attempt SHALL also give each withdrawal and reinstatement of its entry (`specs/platform/entries` "Record of a withdrawal").

#### Scenario: Withdrawn entry among the results
- **WHEN** one of 30 entries that completed an attempt is withdrawn after the close
- **THEN** its attempt is returned with its outcomes and says that its entry is withdrawn, and the other 29 say that theirs is not

### Requirement: Results of a candidate record
The assessment platform SHALL return to a request with `results:read` the attempts of a candidate record in every examination of the organisation, each as "Results of an examination" states, with its examination.

#### Scenario: Candidate in two examinations
- **WHEN** a candidate record has one completed attempt in each of two examinations
- **THEN** both attempts are returned, each with its examination's title and its `SCORE`

### Requirement: Reading a result
The assessment platform SHALL return to a request with `results:read` the result of one attempt with its status, its outcomes, when it was released and by whom, if it was, each termination of the attempt that a request asked for and its lifting, with who asked for it, when, and why, and each revision of it ("Revisions of a result").

#### Scenario: Attempt terminated and cleared
- **WHEN** an administrator reads the result of an attempt that was terminated for misconduct, and whose termination was lifted after the close
- **THEN** the result lists the termination with its reason and who asked for it, and after it the lifting with its own

#### Scenario: Who released a result
- **WHEN** an administrator releases the results of an examination and another reads the result of one of its attempts
- **THEN** the result names the first as who released it, and it names no one before the release

#### Scenario: Result without the content scope
- **WHEN** a platform credential with `results:read` and without `content:read` reads the same result
- **THEN** it is returned with its status, outcomes, and revisions, and with no file and no comment

### Requirement: Revisions of a result
Each revision of a result SHALL state its time and what made it: `completion`, `mark`, `correction`, `outcome_given`, `cohort_scores`, `rescored`, or `last_report`, once a CAT engine has counted the last answers after the end of the attempt. A `correction` SHALL name the response it corrected, with the score it replaced and the one it gave.

#### Scenario: Revisions after a correction
- **WHEN** an administrator reads the result of an attempt whose one essay was marked and then corrected
- **THEN** the result lists a revision `completion`, then a `mark`, and then a `correction`, which names the essay, its points before and after, and the total before and after

### Requirement: Moment an attempt completed
Wherever the assessment platform says when an attempt completed, in the results, the revision `completion` of one, their export, a score report, and the report of an examination, it SHALL give the moment the kernel does (`specs/kernel/results` "Moment an attempt completed"), and by that moment it SHALL tell the candidate whether their time or their examination ended the attempt, however late the kernel or the assessment platform came to it.

#### Scenario: Time that ran out before an end the kernel missed
- **WHEN** the time of an attempt runs out 10 minutes before its examination ends, and the kernel, which did not run meanwhile, completes the attempt 10 minutes after that end
- **THEN** the results and the report of the examination say that the attempt completed when its time ran out, and its candidate reads that their time ran out

### Requirement: Scores still awaited
The results of an examination and of a candidate record and the result of an attempt SHALL give a test outcome that rests on a score still awaited (`specs/kernel/results` "Outcomes not yet settled") without a value, and SHALL leave out an item's outcome that awaits its score or rests on one that does (`specs/kernel/results` "Scores an item awaits"), since the kernel counts such a score as 0 until it is given.

#### Scenario: Final score before a score from elsewhere is given
- **WHEN** an administrator reads the results of an examination, and the result of an attempt whose `SKB` is 25 of 500 and whose `SKD` nobody has given, in a test whose `FINAL` counts `SKD` for 40 of 100 and `SKB` for 60
- **THEN** both name `SKD` and `FINAL` without a value, and `SKB` with 25

#### Scenario: Essay not marked among the items
- **WHEN** a platform credential without `marks:read` reads the result of an attempt whose essay, worth 5 points, awaits its mark
- **THEN** the essay is returned with its maximum and with no outcome

#### Scenario: Essay of two criteria
- **WHEN** an administrator reads the result of an attempt whose essay has as `SCORE` the sum of `CONTENT` and `LANGUAGE`, its document, and the essay alone, before and after a marker gives 2 and 1
- **THEN** each gives the essay no `SCORE` before, and 3 after

### Requirement: Result whose marks no longer agree
While a response that was settled awaits a mark again (`specs/platform/marking` "Mark changed by its marker"), its result SHALL be `awaiting_marking` to staff and in an export, SHALL have no rank, and SHALL have every outcome of the test and of that item rest on a score still awaited, although the kernel holds the score of before.

#### Scenario: Marks that no longer agree
- **WHEN** two marks of 4 have settled an essay of a ranked examination with a tolerance of 1, and one of the two markers changes theirs to 1
- **THEN** the list of results, the result of the attempt, and the export give the result as awaiting a mark, without a score, and the entry has no rank; and once a third marker gives the 4 of before, each gives 4 as final

### Requirement: What a revision changed
Each revision of a result after the first SHALL name each test outcome that was given from outside the test, and each other outcome candidates read whose value it changed, with the value before and after, without one that rested on a score then awaited. One of an outcome staff gave SHALL also name who gave it and why, as they wrote it. The first revision with an annulled item SHALL name it, with who annulled it, when, and why (`specs/platform/rescoring` "Annulling a question").

#### Scenario: Score from elsewhere changed after the release
- **WHEN** an administrator gives an entry 350 for `SKD`, from 0 to 550, which its test needs from elsewhere, whose `SCORE` is 25 of 500, releases its result, and then gives 450 with the reason `Mistyped`, in a test whose `NILAI_AKHIR` counts `SKD` for 40 of 100 and `SCORE` for 60
- **THEN** the last revision is `outcome_given`, names the administrator, that reason, `SKD` from 350 to 450, and `NILAI_AKHIR` from 28.455 to 35.727

#### Scenario: Interview put right while the cohort score is due
- **WHEN** a staff member puts the interview of a candidate right from 400 to 350, in an examination whose cohort scores cannot be computed, since another candidate has no interview
- **THEN** the last revision names the interview from 400 to 350 and the total that counts it, and nothing as left out

### Requirement: Rescoring that made a revision
A revision that a rescoring made SHALL name each rescoring whose versions are the first to score it: who asked for it, when, and why, each version of a question or of the test with the one it took the place of, and each pass mark that the version of the test moved, before and after. Of several versions of the test that reached it at once it SHALL name each so, against the one before. A rescoring or annulment of another client of the kernel SHALL be named without a person, a time, and a reason.

#### Scenario: Answer key corrected twice after the release
- **WHEN** one administrator rescores an examination whose results are released with version 2 of a question, for the reason "A is right", and another then with version 3, for the reason "C is, and not A"
- **THEN** the second revision of a candidate who chose A names the first administrator, the time, that reason, and version 2 in the place of version 1, with their point, and the third the other administrator, the time, the other reason, and version 3 in the place of version 2, without it

#### Scenario: Pass mark moved
- **WHEN** an administrator rescores an examination, for the reason "The least score was to be 28", with version 2 of its test, which passes from 28 points of `SCORE` on where version 1 passed from 25
- **THEN** the last revision of a candidate with 25 points names the administrator, the time, that reason, version 2 of the test in the place of version 1, and the pass mark of `SCORE` as 25 before and 28 after

#### Scenario: Question corrected with its test
- **WHEN** an examination is rescored with version 2 of its test, which holds version 2 of a question
- **THEN** the revision names one rescoring, with version 2 of both in the place of version 1

#### Scenario: Two versions of the test at once
- **WHEN** one administrator rescores an examination with version 2 of its test, which passes from 28 points on where version 1 passed from 25, and before that reached a result another does with version 3, which holds version 2 of a question
- **THEN** its next revision names both: the first with version 2 of the test in the place of version 1 and the pass mark, the other with version 3 in the place of version 2 and with the question

#### Scenario: Question put back and brought again by the test
- **WHEN** one administrator rescores an examination with version 2 of a question, another puts version 1 back, and a third then rescores it with version 2 of its test, which moves the pass mark and holds version 2 of the question
- **THEN** the last revision names the third alone, with version 2 of the test and of the question, each in the place of version 1, and with the pass mark

#### Scenario: Question corrected after its test and put back
- **WHEN** one administrator rescores an examination with version 3 of its test, which holds version 2 of a question, another then with version 3 of the question, and a third with its version 2 again, each once the one before has ended
- **THEN** the first of three revisions names the first alone, with version 3 of the test and version 2 of the question, each in the place of version 1, the next the second alone, with version 3 of the question in the place of version 2, and the last the third alone, with version 2 in the place of version 3

#### Scenario: Rescoring repeated after another
- **WHEN** an administrator rescores an examination with version 2 of a question and receives no answer, another then rescores it with version 3, and the first repeats the request
- **THEN** the revision with version 2 names the first administrator and the time of their first request, and the one with version 3 the other

#### Scenario: Test corrected by another client in between
- **WHEN** an administrator rescores an examination with version 2 of its test, another client of the kernel then rescores its delivery with version 3, and another administrator the examination with version 4
- **THEN** the last revision names the second administrator alone, with version 4 in the place of version 3, and the one before it nobody, with version 3 in the place of version 2

#### Scenario: Question annulled by another client
- **WHEN** another client of the kernel annuls a question worth 5 points for the delivery of an examination, and a candidate who answered it wrong has 5 points more
- **THEN** the revision that gave them the points names the question as annulled, without a person, a time, and a reason

### Requirement: What the candidate reads of a result
The result of an attempt SHALL hold the outcomes its candidate reads once it is released (`specs/platform/results-release` "Outcomes candidates read"), with their maxima, and without a value where one rests on a score still awaited; the rank of its entry, where this attempt decides it; the number of its issued score report (`specs/platform/score-reports` "Issuing a report"), where it has one; and the title and the version of the test.

#### Scenario: Score that rests on answers not marked
- **WHEN** an administrator reads the result of an attempt of which two answers, worth 10 of the 12 points of its test, await a mark
- **THEN** it names what the candidate reads as `SCORE`, of 12, without a value, though the kernel counts each of the two as 0

#### Scenario: Report replaced after a correction
- **WHEN** an administrator reads the result of an attempt whose score was corrected after its report was issued, once the report is replaced
- **THEN** it names the number of the report that replaced the first

### Requirement: Attempts beside a result
The result of an attempt SHALL name each completed attempt of its entry by its number, and say which of them the entry is ranked by (`specs/platform/ranks` "Rank"). It SHALL say whether its candidate can still cancel it (`specs/platform/results-release` "Cancelling a result").

#### Scenario: First of two attempts
- **WHEN** a candidate completes two attempts of an examination that ranks by the first, and an administrator reads the result of each
- **THEN** both name the first and the second as 1 and 2, and the first as the one that the entry is ranked by

#### Scenario: Result that can still be cancelled
- **WHEN** of three candidates who may cancel their result one has not chosen, one has cancelled it, and one has kept it, and an administrator reads the three results before the close and the first again after it
- **THEN** the first alone says before the close that it can still be cancelled, and none does after it

### Requirement: Items of a result
The result of an attempt SHALL hold each item the attempt was given, in the order of the numbers the candidate saw, and SHALL leave out one that a pre-condition or a branch rule passed over. Each SHALL have its number, whether the candidate opened it, whether its answer is right, or that it is annulled, its outcomes, its duration, and the greatest score that the version which scored it declares, or would have.

#### Scenario: Question never opened
- **WHEN** a candidate answers the first of three questions wrong, opens no other, and ends the attempt
- **THEN** the result holds the three with the numbers 1, 2, and 3, the first opened and the others not, and none of them right

### Requirement: Answers of a result
To a request with `results:read` that also has `content:read`, or `results:release` once the examination is closed, the assessment platform SHALL return, for each item, its title, the options chosen and those right, the correct responses, and the candidate's responses, files, and comment, and, one at a time, the item as the candidate saw it, one that a person scores with its rubric. Before the close `results:release` alone SHALL be refused an item or a file with 409 and `examination_not_closed`.

#### Scenario: Results role before and after the close
- **WHEN** a staff member holding only the results role opens the first item of a result, which its candidate answered `ChoiceA` in place of `ChoiceB`, before the examination is closed, again after, and then the same item in the item bank
- **THEN** the first is refused with 409 and `examination_not_closed`, the second gives the question, the answer, and the right one, and the third is refused with 403 and names `content:read`

#### Scenario: Comment and file of a candidate
- **WHEN** an administrator reads the result of an attempt in which the candidate uploaded a file to one item and saved a comment on another
- **THEN** the first item is returned with the file and the second with the comment

#### Scenario: File of another attempt
- **WHEN** an administrator asks for a file as one of an attempt, which another attempt holds
- **THEN** the assessment platform refuses with 404, as for a file that does not exist

#### Scenario: Question as it was asked
- **WHEN** an administrator reads the essay item, the third of its test, of a completed attempt whose essay was marked 4 of 5
- **THEN** the item is returned with the question, its rubric, the candidate's text, and `SCORE` with the value 4 and the maximum 5, and the result gives it the number 3

### Requirement: Options of a result without labels
Where a question asks for one response and its options have no labels, the result of an attempt SHALL name those chosen and those right as "Names in the table of the answers" states.

#### Scenario: Options without letters
- **WHEN** an administrator reads the result of a candidate who chose "Mars" and "The red planet", the two right ones, in a question whose options have no letters
- **THEN** the question is returned with both named so among those chosen and those right

### Requirement: Outcomes without content
A result returned to any other request with `results:read` SHALL hold, for each item, what "Items of a result" states, and SHALL hold no response, no correct response, and no part of the item.

#### Scenario: Platform credential without the content
- **WHEN** a platform credential with `results:read` and without `content:read` reads the result of an attempt
- **THEN** each item is returned with its `SCORE` and duration and without the candidate's response

#### Scenario: Administrator reading a result
- **WHEN** an administrator reads the same result
- **THEN** each item is returned with its outcomes, its duration, and the candidate's response

### Requirement: Results read while they change
When an entry's results were released, by whom, its rank, and the termination, cancellation, or withdrawal that leaves it without one SHALL be returned as they stood at one moment, in the result of one attempt, the results of an examination, and their export, whatever changes while they are read. A mark SHALL be returned as of when its attempt is read, which in an export is up to its end.

#### Scenario: Release and rank during a reading
- **WHEN** a release of an entry and a change of its rank commit while an administrator's request for its result, for the results of its examination, or for their export is being read
- **THEN** that answer shows neither of them, and the answer to a later request shows them

### Requirement: Outcome a CAT engine left out
A completed result that awaits a test outcome declared `externalMachine` that no cohort score targets, as when its CAT engine failed or has yet to count the last answers, SHALL have the status `awaiting_outcome`, and a release by staff SHALL leave its entry out. The result of an attempt SHALL name each outcome declared so that the entry does not hold (`specs/platform/entries` "Score from elsewhere"), with its label, its base type, its declared range, and whether the result awaits it.

#### Scenario: Engine that reports no ability
- **WHEN** a candidate completes an adaptive test that declares the test outcome `THETA` `externalMachine`, and its CAT engine has reported no `THETA`
- **THEN** the attempt is returned with the status `awaiting_outcome`, its result names `THETA` as awaited, and a release after the close names its entry with `result_not_final`

### Requirement: Sections a CAT engine's failure cut short
The results of an examination, those of a candidate record, and the result of an attempt SHALL name, for each completed attempt, the QTI identifier of each adaptive section that ended with the items presented so far because its CAT engine failed for the whole retry period, and none for an attempt whose sections all ended as their engines said.

#### Scenario: Engine down during one candidate's section
- **WHEN** two candidates complete an adaptive test, and the CAT engine of its section `S1` failed for 10 minutes during the attempt of the first
- **THEN** the results of the examination name `S1` for the first candidate's attempt and no section for the second's

### Requirement: Giving an outcome a CAT engine left out
A request with `results:write` SHALL give an outcome that a result names so ("Outcome a CAT engine left out") a number of its base type within its declared range, or NULL, by which the result goes without it, whether the result awaits it or holds a value. The value SHALL replace the earlier one, and the same value again SHALL change nothing, unless a rescoring has outdated the outcome. A change of a released result SHALL state its reason, of at most 2,000 characters.

#### Scenario: Ability given by an administrator
- **WHEN** an administrator gives `THETA` of a result that awaits it the value 0.7
- **THEN** the result is `final` with `THETA` 0.7, which it names as no longer awaited, its entry can be released, and the audit trail names the administrator, the attempt, and `THETA`

#### Scenario: Released score changed without a reason
- **WHEN** an administrator gives `THETA` of a released result, which holds 0.7, the value 0.9 without a reason, and then 0.7
- **THEN** the assessment platform refuses the first with 422, naming `/reason`, and answers the second, and the result is unchanged

#### Scenario: Result that goes without the ability
- **WHEN** an administrator gives `THETA` of a result that awaits it NULL
- **THEN** the result is `final`, `THETA` holds no value, and its entry can be released

#### Scenario: Outcome the test computes
- **WHEN** an administrator gives the test outcome `SCORE`, which outcome processing sets, the value 5
- **THEN** the assessment platform refuses with 404, and the result is unchanged

### Requirement: Scores replaced as they were read
A request that corrects a score of a response, gives an outcome a CAT engine left out, or gives one entry a score from elsewhere SHALL be conditional as a `PATCH` is (`specs/services/api-conventions` "Changes made on what was read"), on the `ETag` of the marks of the response, of the result, or of the entry. A mark taken meanwhile SHALL refuse nobody. A `PUT` of the score held already SHALL be answered as carried out, whatever tag it sends, since the answer to it may have been lost.

#### Scenario: Two people correct one score
- **WHEN** two administrators read the marks of a response whose score is 3, the first corrects it to 4 with "Appeal 2027-014 upheld", and the second then to 5 on what they read
- **THEN** the second is refused with 412 and `precondition_failed`, the result holds 4, and the marks read again name the first administrator and their reason

#### Scenario: Two people give one ability at the same moment
- **WHEN** two administrators read a result that awaits `THETA`, and one gives it 0.7 while the kernel is taking the 0.9 of the other
- **THEN** the first is refused with 412 and `precondition_failed`, and the result holds 0.9 and one revision more

#### Scenario: Ability given while a mark is taken
- **WHEN** an administrator gives `THETA` 0.7, and the kernel takes a mark of the same attempt before it takes the 0.7
- **THEN** the administrator is answered with 0.7, and the result holds both

#### Scenario: Two abilities given while a mark is taken
- **WHEN** two administrators read a result that awaits `THETA`, and before the kernel takes the 0.7 of the one, it takes a mark of the same attempt and the 0.9 of the other
- **THEN** the first is refused with 412 and `precondition_failed`, and the result holds the mark and 0.9

#### Scenario: Two people give an entry one score
- **WHEN** two administrators read an entry that holds 350 for `SKD`, the first gives it 450, and the second 355 on what they read
- **THEN** the second is refused with 412 and `precondition_failed`, and the entry holds 450

#### Scenario: Score of a program that has not read the entry
- **WHEN** a program gives an entry that holds 350 for `SKD` the score 398 without `If-Match`, and then with `If-Match: *`
- **THEN** the first is refused with 428 and `precondition_required`, and the second gives the entry 398

#### Scenario: Score sent again after a lost answer
- **WHEN** a program gives an entry that it read 398 for `SKD`, gets no answer, and sends the same request again
- **THEN** the second is answered with the entry and its 398, and the audit trail holds one `outcome.supply`

### Requirement: Export
The assessment platform SHALL return to a request with `results:read` the results of an examination as UTF-8 comma-separated values, a row for each attempt, with the columns `reference`, `name`, `room`, `groups`, `attempt`, `attempt_id`, `status`, `started_at`, `completed_at`, `released_at`, `withdrawn`, and one for each outcome the test declares, `groups` holding the names of the candidate's groups with `;` between two.

#### Scenario: Export of thirty attempts
- **WHEN** an administrator exports the results of an examination with 30 attempts whose test declares `SCORE` and `PASSED`
- **THEN** the file has a header row and 30 rows, each with a `SCORE` and a `PASSED` column

#### Scenario: Export with a withdrawn entry
- **WHEN** an administrator exports the results of an examination of 2 entries with one attempt each, one of them withdrawn after its release
- **THEN** its row holds `true` as `withdrawn` beside its status, its outcomes, and when it was released, and the other `false`

#### Scenario: Room and groups of a candidate
- **WHEN** an administrator exports the results of an examination, one of whose candidates sits in the room "Lab 1" and belongs to the groups "Year 12" and "Resit"
- **THEN** the candidate's row holds `Lab 1` as `room` and `Resit;Year 12` as `groups`

#### Scenario: Name that holds a comma
- **WHEN** a candidate is named `Santoso, Budi`
- **THEN** the row holds the name in double quotes, as RFC 4180 writes a field that holds a comma

### Requirement: Report numbers in an export
An export of an examination that issues score reports, or did, SHALL hold, right after `withdrawn`, the column `report_number`, with the number of the report issued for the attempt, and `withdrawn_report_numbers`, with those of its reports withdrawn since, in the order they were issued and with a space between two. Once the examination is deleted, the file alone tells them.

#### Scenario: Export after two reports were withdrawn
- **WHEN** an administrator twice withdraws the entry of a candidate who holds a score report and reinstates it, and exports the results once the third report is issued
- **THEN** the candidate's row holds the third number as `report_number`, and the first and the second, in this order, as `withdrawn_report_numbers`, which is empty in the rows of the others

#### Scenario: Export once score reports are turned off
- **WHEN** the score reports of an examination are turned off, the one issued is withdrawn since its candidate is renamed, and the results are exported
- **THEN** the candidate's row holds its number as `withdrawn_report_numbers`, and nothing as `report_number`

### Requirement: Candidates without an attempt in an export
At a request with `without_attempt=true`, an export SHALL also hold, in the order of the candidates' references, a row for each entry that is not withdrawn and whose candidate had made no attempt when the export began, with the state of the entry as its `status`, and its columns of an attempt, of a rank, and of the outcomes empty.

#### Scenario: Candidates who made no attempt in an export
- **WHEN** an administrator exports with `without_attempt=true` the results of an examination of 5 entries, one with a final result, one `absent`, one `refused`, one `waiting`, and one withdrawn before any attempt
- **THEN** the file has 4 rows, with the `status` `final`, `absent`, `refused`, and `waiting`, and nothing as `attempt`, `rank`, and `SCORE` in the last three
- **AND** an export without the parameter has the first alone

### Requirement: Outcomes an export leaves empty
An export SHALL leave empty an outcome that rests on a score still awaited (`specs/kernel/results` "Outcomes not yet settled"), which counts as 0 until it is given.

#### Scenario: Candidate without the score of an earlier stage
- **WHEN** an administrator exports the results of a candidate who ended a test with `SCORE` 25, whose `NILAI_AKHIR` is computed from `SCORE` and the score `SKD` from elsewhere, before `SKD` is given and after it is given as 350
- **THEN** the row first holds `awaiting_outcome`, 25 as `SCORE`, and nothing as `SKD` and `NILAI_AKHIR`, and then `final`, 350, and the final score

### Requirement: Columns before the outcomes
An export SHALL hold, between `withdrawn` and the outcomes, the column `sections_cut_short` in an examination whose test has an adaptive section, `terminated` in every one, `rank` and `rank_final` in one that states a rank, and `within_cut` where its rank states a cut, empty until the ranks are final (`specs/platform/ranks` "Final rank").

#### Scenario: Export with a rank
- **WHEN** an administrator exports the results of an examination that ranks, of 3 entries with one attempt each, one of them cancelled
- **THEN** the `rank` column holds the ranks of the 2 others, and is empty in the row of the cancelled attempt, whose `status` is `cancelled`

#### Scenario: Export of a terminated attempt
- **WHEN** an administrator exports the results of an examination that ranks, of 2 entries with one attempt each, one of them terminated by an invigilator
- **THEN** its row holds `true` as `terminated` and an empty `rank`, and the other `false` and 1

#### Scenario: Export of a terminated attempt without ranks
- **WHEN** an administrator exports the results of an examination without a rank, of 2 entries with one attempt each, one of them terminated by an invigilator
- **THEN** its row holds `true` as `terminated`, before the outcomes, and the other `false`

#### Scenario: Export with a cut
- **WHEN** an administrator exports the results of an examination whose rank states a cut, of 3 entries with one attempt each, ranked 1 and 2 within the cut and 3 outside it
- **THEN** the `within_cut` column holds `true`, `true`, and `false`

#### Scenario: Export before the last mark
- **WHEN** an administrator exports the results of a closed examination whose rank states a cut, of 2 entries, one of which awaits a mark
- **THEN** the row of the other holds 1 as `rank`, `false` as `rank_final`, and an empty `within_cut`

#### Scenario: Export of a section cut short
- **WHEN** an administrator exports the results of an examination of an adaptive test, in one attempt of which its CAT engine's failure cut the sections `S1` and `S2` short, and in another none
- **THEN** the `sections_cut_short` column holds `S1 S2` in the row of the first, and is empty in the row of the other

### Requirement: Outcomes of an export named for people
At a request with `labels=true`, an export SHALL name the column of an outcome by its `interpretation`, with its identifier after it where another outcome's column, or one that an export has beside those of the outcomes, has the same name. An outcome that has none, or one a spreadsheet program would read as a formula, SHALL keep its identifier.

#### Scenario: Export for people to read
- **WHEN** an administrator exports with `labels=true` the results of an examination whose test declares `SCORE` without an `interpretation`, and `PASSED` with "Lulus" as its `interpretation`
- **THEN** the last two columns are named `SCORE` and `Lulus`

#### Scenario: Label that another column has as its name
- **WHEN** a test declares `SCORE` without an `interpretation`, `TOTAL` with "SCORE", and `PLACE` with "rank" as theirs, and an administrator exports its results with `labels=true`
- **THEN** their columns are named `SCORE`, `SCORE (TOTAL)`, and `rank (PLACE)`

### Requirement: Length of an outcome's label
Wherever the assessment platform names an outcome by the `interpretation` its test declares, or a candidate's outcome by its identifier for want of one, on a page, in a score report, and in an export, the name SHALL have at most 200 characters, as the title of a section ("Assembly", `specs/platform/test-assembly`): a longer one SHALL be cut there and end in `…`.

#### Scenario: Score named by a whole page of text
- **WHEN** an imported test declares its `SCORE` for the view `candidate` with an `interpretation` of 5,000 letters, and an attempt of it is released with a score report
- **THEN** the attempt's result that staff read, the candidate's results, the report, and an export with `labels=true` name the score by its first 199 letters and `…`

### Requirement: Exported outcomes are not formulas
An export SHALL write a text, of an outcome or of the table of the answers, that a spreadsheet program would read as a formula, one that starts with a character `specs/platform/candidates` "Names and references are not formulas" lists, in the JSON binding of QTI values; and so one that starts with `{`, so that a cell that starts so is always in that binding.

#### Scenario: Outcome that starts as a formula
- **WHEN** an attempt's outcome `COMMENT` is the string `=1+1`
- **THEN** its column holds `{"base":{"string":"=1+1"}}`, which a spreadsheet program shows as text

#### Scenario: Answer that reads as a formula or as a value
- **WHEN** a candidate types `=1+1`, `{"base":{"string":`, and a text of 10,000 characters as the answers to three questions, and the answers are exported
- **THEN** the cells of the first two hold them in the JSON binding, from which they are read as typed, and the third as it was typed

### Requirement: Export sent as it is written
The assessment platform SHALL read, write, and send an export 100 entries at a time, in the order of their candidates' references, holding of every other entry its identifier and what "Results read while they change" has of one moment alone, that at which the export begins. A failure of the kernel after the first rows SHALL end the answer before its last chunk, which a client reads as incomplete.

#### Scenario: Kernel gone during an export
- **WHEN** an administrator exports the results of an examination of 101 completed attempts, and the kernel fails to answer the second request for them
- **THEN** the answer begins with 200 and the rows of the first 100 attempts, and ends before its last chunk

#### Scenario: Export of a large examination
- **WHEN** an administrator exports the results of an examination of 100 ranked entries, and then those of one of 10,000
- **THEN** the second takes at most 2 MiB of memory more than the first

#### Scenario: Release, ranks, and what takes them away during an export
- **WHEN** an administrator exports the results of an examination of 101 ranked entries, and while the kernel is asked for the first 100 results, all are released and withdrawn, their ranks change, and their attempts are terminated and their results cancelled
- **THEN** every row holds the rank its entry had when the export began, and no release, withdrawal, termination, or cancellation

### Requirement: Table of the answers
The assessment platform SHALL return to a request with `results:read` the answers of an examination as UTF-8 comma-separated values, sent and recorded as its results are: a row for each question that a completed attempt was given, with whose it is, its number, the item, whether it was opened, is annulled, and is right, its score, and the greatest it gives. Those of cancelled results and withdrawn entries SHALL be left out.

#### Scenario: Answers of a candidate
- **WHEN** a member with the role `results` exports the answers of an examination of 4 questions, whose candidate answered the first right, the next two wrong, and never opened the fourth
- **THEN** the candidate has 4 rows, numbered 1 to 4, the first with `true` as `correct` and the score 1, the others with `false` and 0, and the fourth with `false` as `opened`

#### Scenario: Answers of a withdrawn entry
- **WHEN** one of the 2 entries of a closed examination is withdrawn, and the answers are exported
- **THEN** the table holds those of the other alone

### Requirement: Content in the table of the answers
The table SHALL hold the title of a question, the answer, and the right answer for whoever may read them in a result ("Answers of a result") alone, and the audit trail SHALL then hold that they read the test.

#### Scenario: Answers before the close, and after it
- **WHEN** a member with the role `results` exports the answers before the close, and again after it, of a question whose option `X2` has the label "B", and of one that shuffles its options "Mars" and "Venus"
- **THEN** the first table holds neither a title nor an answer, the second "B" and "Mars, Venus", and the audit trail one reading of the test

### Requirement: Names in the table of the answers
The table SHALL name an option by the label its candidate saw, where every candidate saw the same; or else by its first words, as the gap it stands in has them, with its number where another begins alike; a place on a picture by its name; and a statement, and a gap filled from a bank of words, by its number. The values SHALL stand in the order of the question: those of several gaps or parts in the order of its text.

#### Scenario: Answers to the gaps of a text
- **WHEN** the gaps of "Mars … red and … two moons.", whose lists "is" and "are", and "have" and "has", both name their choices `A` and `B`, are answered with "is" and "has"
- **THEN** the answer is `is; has`, also where the identifier of the second gap comes before that of the first

#### Scenario: Option that holds a table
- **WHEN** every candidate saw the options A and B of an imported question, the first of which holds a table, in one order, and one chose the first
- **THEN** the answer is `A`

#### Scenario: Answers after a correction that moves the options
- **WHEN** a candidate chose "Saturn", which they saw as D, and the question is rescored with a version in which "Saturn" is right and stands first
- **THEN** the answer and the right answer are both `D`

### Requirement: Names after a correction
Of a rescored question, the table and the result of an attempt SHALL name an option chosen as its candidate read it; and a right one by the label or the number that its candidate saw before it, or else as the version that scored it has it.

#### Scenario: Answers after a correction that rewords an option
- **WHEN** a candidate chose the option `B`, "Mercury", and the question is rescored with a version in which `B` is "Mars" and right
- **THEN** the table and the result of the attempt give "Mercury" as the answer and "Mars" as the right one

#### Scenario: Answers after a correction that takes out the option chosen
- **WHEN** the question is then rescored with a version that has no option `B`, and in which `D`, "Saturn", is right
- **THEN** both still give "Mercury" as the answer, now wrong, and "Saturn" as the right one

#### Scenario: Correction of a question that shuffled its options
- **WHEN** a candidate chose "Venus" in a question that shuffles its lettered options, and the question is rescored with a version that keeps them in order and has "Venus, the second planet" in its place, which is right
- **THEN** the table gives "Venus" as the answer and "Venus, the second planet" as the right one

### Requirement: Scores of one state in a file
An export of the results of an examination, that of its answers, and the document of its score reports SHALL hold the scores of one state of it. Each SHALL be refused with 409 while the examination is rescored, with `rescoring_in_progress`, or its cohort scores are computed, with `cohort_scoring_in_progress`; and an answer during which either begins or ends SHALL end before its last chunk, so that nobody takes it for whole.

#### Scenario: Export while a rescoring goes on
- **WHEN** an administrator exports the results of an examination and its answers, and asks for the document of its score reports, before a rescoring of it has ended
- **THEN** each is refused with 409 and `rescoring_in_progress`

#### Scenario: Export while cohort scores are computed
- **WHEN** an administrator asks for the same while the cohort scores of the examination are computed
- **THEN** each is refused with 409 and `cohort_scoring_in_progress`

#### Scenario: Rescoring begun during an export
- **WHEN** an administrator exports the results of an examination of 101 completed attempts, and rescores it while the kernel is asked for the first 100
- **THEN** the answer ends before its last chunk

### Requirement: Turns of reading results
An instance SHALL answer at most 2 readings of one organisation's results at once, and 4 of all organisations': the lists of an examination's results and of a candidate record's, the exports, and the document of an examination's score reports, each to its last byte. Another SHALL wait for its turn before it reads anything, for up to 10 seconds, and SHALL then be refused with 503, `temporarily_unavailable`, and `Retry-After`. No other request SHALL wait for one of these turns.

#### Scenario: Readings beyond the turns
- **WHEN** two lists of an organisation's results wait for the kernel, and its staff ask for a third, for the results of a candidate record, for both exports, and for the document of the score reports
- **THEN** each of these five is refused with 503, `temporarily_unavailable`, and `Retry-After: 10` after 10 seconds, and has asked the kernel nothing; once the two lists are answered, each reading is answered again

#### Scenario: Others beside an organisation's readings
- **WHEN** two lists of an organisation's results wait for the kernel, and four more readings of them for a turn
- **THEN** a list of another organisation's results is read, a candidate of the first organisation enters, and an invigilator admits them, each without waiting for a turn

#### Scenario: A third organisation beside two busy ones
- **WHEN** two organisations have each sent 100 readings of their results, and a third organisation sends one
- **THEN** it waits behind no more than the two turns of each of them

#### Scenario: Every turn of an instance taken
- **WHEN** two lists of each of two organisations' results wait for the kernel, and a third organisation asks for a list of its own
- **THEN** it is refused with 503, `temporarily_unavailable`, and `Retry-After: 10` after 10 seconds, and has asked the kernel nothing
