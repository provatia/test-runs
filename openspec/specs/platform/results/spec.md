# platform/results Specification

## Purpose

Defines how staff read the results of an examination and of a candidate, how results are held back until they are released, what a candidate reads once they are, and their export.

## Requirements

### Requirement: Results of an examination
The assessment platform SHALL return to a request with `results:read`, for each attempt of each entry of an examination, the candidate's name and reference, the attempt's number, when it started and completed, its status, `in_progress`, `awaiting_marking`, `awaiting_cohort_scores` while only cohort scores are missing, `awaiting_outcome`, `final`, or `cancelled`, the test's outcomes with their declared maxima, whether and when the entry's results were released, and the rank of "Reading a rank".

#### Scenario: One essay not marked
- **WHEN** an examination has 30 completed attempts of which 29 are fully scored and 1 awaits a mark
- **THEN** 29 attempts are returned with the status `final` and their `SCORE`, and 1 with `awaiting_marking`

#### Scenario: Awaiting cohort scores
- **WHEN** an examination with one cohort score has 30 completed attempts, all machine scored, before its cohort scores are computed
- **THEN** the 30 attempts are returned with the status `awaiting_cohort_scores`

#### Scenario: Cancelled result among the results
- **WHEN** a candidate of an examination of 30 completed attempts cancels their result
- **THEN** that attempt is returned with the status `cancelled` and its outcomes, and the other 29 with their own status

### Requirement: Results of a withdrawn entry
The results of an examination and of a candidate record, the result of an attempt, and the export SHALL hold the attempts of a withdrawn entry with their outcomes, and SHALL say that it is withdrawn. The result of an attempt SHALL also give each withdrawal and reinstatement of its entry (`specs/platform/examinations` "Record of a withdrawal").

#### Scenario: Withdrawn entry among the results
- **WHEN** one of 30 entries that completed an attempt is withdrawn after the close
- **THEN** its attempt is returned with its outcomes and says that its entry is withdrawn, and the other 29 say that theirs is not

### Requirement: Outcome a CAT engine left out
A completed result that awaits a test outcome declared `externalMachine` that no cohort score targets, as when the CAT engine that would set it failed, SHALL have the status `awaiting_outcome`, and a release by staff SHALL leave its entry out. The result of an attempt SHALL name each outcome declared so, with its label, its base type, its declared range, and whether the result awaits it.

#### Scenario: Engine that reports no ability
- **WHEN** a candidate completes an adaptive test that declares the test outcome `THETA` `externalMachine`, and its CAT engine has reported no `THETA`
- **THEN** the attempt is returned with the status `awaiting_outcome`, its result names `THETA` as awaited, and a release after the close names its entry with `result_not_final`

### Requirement: Sections a CAT engine's failure cut short
The results of an examination, those of a candidate record, and the result of an attempt SHALL name, for each completed attempt, the QTI identifier of each adaptive section that ended with the items presented so far because its CAT engine failed for the whole retry period, and none for an attempt whose sections all ended as their engines said.

#### Scenario: Engine down during one candidate's section
- **WHEN** two candidates complete an adaptive test, and the CAT engine of its section `S1` failed for 10 minutes during the attempt of the first
- **THEN** the results of the examination name `S1` for the first candidate's attempt and no section for the second's

### Requirement: Giving an outcome a CAT engine left out
A request with `results:write` SHALL give a test outcome declared `externalMachine` that no cohort score targets a number of its base type within its declared range, or NULL, by which the result goes without it, whether the result awaits it or holds a value, before a release and after it. The value SHALL replace the earlier one, and the same value again SHALL change nothing.

#### Scenario: Ability given by an administrator
- **WHEN** an administrator gives `THETA` of a result that awaits it the value 0.7
- **THEN** the result is `final` with `THETA` 0.7, which it names as no longer awaited, its entry can be released, and the audit trail names the administrator and the attempt

#### Scenario: Result that goes without the ability
- **WHEN** an administrator gives `THETA` of a result that awaits it NULL
- **THEN** the result is `final`, `THETA` holds no value, and its entry can be released

#### Scenario: Outcome the test computes
- **WHEN** an administrator gives the test outcome `SCORE`, which outcome processing sets, the value 5
- **THEN** the assessment platform refuses with 404, and the result is unchanged

### Requirement: Results found by name
The results of an examination SHALL be listed a page of entries at a time, filterable by the start of the candidate's name or reference, compared without regard to case.

#### Scenario: Result found by name or reference
- **WHEN** a request lists the results of an examination of "Candidate 1", `2027-0001`, "Candidate 2", `2027-0002`, and "Candidate 3", `2027-0003`, limited to those starting with `2027-0002`, and then to those starting with "candidate 3"
- **THEN** the results of `2027-0002` alone are returned, and then those of `2027-0003` alone

### Requirement: Results of a candidate record
The assessment platform SHALL return to a request with `results:read` the attempts of a candidate record in every examination of the organisation, each as "Results of an examination" states, with its examination.

#### Scenario: Candidate in two examinations
- **WHEN** a candidate record has one completed attempt in each of two examinations
- **THEN** both attempts are returned, each with its examination's title and its `SCORE`

### Requirement: Outcomes without content
A result returned to a request without `content:read` SHALL hold, for each item, its outcomes and duration, and SHALL hold no response, no correct response, and no part of the item.

#### Scenario: Platform credential without the content
- **WHEN** a platform credential with `results:read` and without `content:read` reads the result of an attempt
- **THEN** each item is returned with its `SCORE` and duration and without the candidate's response

#### Scenario: Administrator reading a result
- **WHEN** an administrator reads the same result
- **THEN** each item is returned with its outcomes, its duration, and the candidate's response

### Requirement: Reading a result
The assessment platform SHALL return to a request with `results:read` the result of one attempt with its status, its outcomes, when it was released and by whom, if it was, and the kernel's revisions of it with their reasons and times.

#### Scenario: Revisions after a correction
- **WHEN** an administrator reads the result of an attempt whose one essay was marked and then corrected
- **THEN** the result lists a revision with the reason `external_score` and a later one with the reason `external_score_corrected`

#### Scenario: Who released a result
- **WHEN** an administrator releases the results of an examination and another reads the result of one of its attempts
- **THEN** the result names the first as who released it, and it names no one before the release

#### Scenario: Result without the content scope
- **WHEN** a platform credential with `results:read` and without `content:read` reads the same result
- **THEN** it is returned with its status, outcomes, and revisions, and with no file and no comment

### Requirement: Results read while they change
When an entry's results were released, by whom, its rank, and the termination, cancellation, or withdrawal that leaves it without one SHALL be returned as they stood at one moment, in the result of one attempt, the results of an examination, and their export, whatever changes while they are read. A mark SHALL be returned as of when its attempt is read, which in an export is up to its end.

#### Scenario: Release and rank during a reading
- **WHEN** a release of an entry and a change of its rank commit while an administrator's request for its result, for the results of its examination, or for their export is being read
- **THEN** that answer shows neither of them, and the answer to a later request shows them

### Requirement: Items of a result
To a request with `results:read` that also has `content:read`, the assessment platform SHALL return, for each item, the candidate's response, files, and comment, and, for one item at a time, the item as the candidate was asked it, with its scoring rubric, its title, and the greatest value of each outcome that the version which scored it declares. Each item of a result SHALL have its number in the test, as the marking progress gives it.

#### Scenario: Comment and file of a candidate
- **WHEN** an administrator reads the result of an attempt in which the candidate uploaded a file to one item and saved a comment on another
- **THEN** the first item is returned with the file and the second with the comment

#### Scenario: Question as it was asked
- **WHEN** an administrator reads the essay item, the third of its test, of a completed attempt whose essay was marked 4 of 5
- **THEN** the item is returned with the question, its rubric, the candidate's text, and `SCORE` with the value 4 and the maximum 5, and the result gives it the number 3

### Requirement: Results are held back
Until an entry's results are released, the assessment platform SHALL give the candidate no outcome and no review of any of its attempts, except the outcomes that "Cancelling a result" gives before the choice.

#### Scenario: Access code entered after the examination
- **WHEN** a candidate enters the access code the day after the examination closed and the entry's results are not released
- **THEN** the assessment platform answers that the results are not released, and returns no outcome

#### Scenario: Outcomes before the choice
- **WHEN** a candidate of an examination whose results are released by staff and whose candidates may cancel a result ends the attempt, keeps the result, and enters the access code after the close, before the release
- **THEN** the candidate read the outcomes before the choice, and the access code entered after the close is answered that the results are not released, with no outcome

### Requirement: Release
A request with `results:release` SHALL release the results of a closed examination, for every entry that is not withdrawn and has a completed attempt that is not cancelled and whose attempts all have the status `final` or `cancelled`, or for the entries it names, and SHALL be answered with the entries released. A release SHALL NOT be withdrawn, and SHALL release no cancelled result and no withdrawn entry.

#### Scenario: Releasing every final result
- **WHEN** an administrator releases the results of a closed examination in which 29 entries have final results and 1 awaits marking
- **THEN** 29 entries are released and the response names the 1 that was not, with the code `result_not_final`

#### Scenario: Absent entry
- **WHEN** an administrator releases the results of a closed examination in which 1 entry made no attempt
- **THEN** that entry is not released and the response does not name it

#### Scenario: Cancelled result left out of the release
- **WHEN** an administrator releases the results of a closed examination in which 29 entries have final results and the candidate of 1 cancelled the result of its only attempt
- **THEN** 29 entries are released, the response does not name the cancelled one, and its candidate reads no outcome

#### Scenario: Entry moved before the release
- **WHEN** an administrator releases the results of a closed examination in which 29 entries have final results and a 30th, with a completed attempt, was moved to the make-up examination
- **THEN** 29 entries are released, and the moved one is neither released nor named

#### Scenario: Result under investigation
- **WHEN** an administrator releases the results of 28 named entries, leaving out one with an incident under investigation
- **THEN** the 28 are released and the candidate of the one left out is still answered that the results are not released

#### Scenario: Examination still published
- **WHEN** an administrator releases the results of a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_not_closed`

### Requirement: Counting a release
The assessment platform SHALL return to a request with `results:read`, how many entries of an examination a release of every entry would release, and which they are, how many it would leave out since an attempt of theirs has a status other than `final` or `cancelled`, and how many are released, so that a release is confirmed with its count and releases those it counted. An entry whose every completed attempt is cancelled SHALL be counted in none of the three.

#### Scenario: Counted before and after
- **WHEN** a request counts the release of an examination of three completed entries, two of them marked, before its release and after it
- **THEN** the counts are 2 to release, named, 1 left out, and 0 released before, and 0, 1, and 2 after

#### Scenario: Counted with a cancelled result
- **WHEN** a request counts the release of an examination of three completed entries, all final, the only attempt of one of them cancelled
- **THEN** the counts are 2 to release, 0 left out, and 0 released

#### Scenario: Counted while cohort scores are awaited
- **WHEN** a request counts the release of an examination of 30 completed entries whose results await only their cohort scores
- **THEN** the counts are 0 to release, 30 left out, and 0 released

### Requirement: Naming an entry that cannot be released
A release that names an entry whose attempt has a status other than `final` or `cancelled`, or that has no completed attempt that is not cancelled, SHALL release none of the entries it names and SHALL name each such entry.

#### Scenario: Named entry awaiting marking
- **WHEN** an administrator releases 3 named entries of which 1 awaits marking
- **THEN** the assessment platform refuses with 409, naming that entry with `result_not_final`, and none of the 3 is released

#### Scenario: Named entry whose result was cancelled
- **WHEN** an administrator releases 3 named entries, the only attempt of one of which was cancelled
- **THEN** the assessment platform refuses with 409, naming that entry, and none of the 3 is released

#### Scenario: Named entry awaiting a cohort score
- **WHEN** an administrator releases 3 named entries of an examination whose cohort scores are not computed
- **THEN** the assessment platform refuses with 409, naming the 3 with `result_not_final`, and none is released

### Requirement: Review policy at the release
At the first release of an examination whose candidates read `score_and_responses` or `score_responses_and_solutions`, the assessment platform SHALL give its delivery the review policy `responses`, until "Solutions after the close" gives another. It SHALL otherwise leave the delivery's review policy `none`. At the first release, whatever the examination's candidates read, it SHALL first have the kernel revoke the candidate session tokens of every completed attempt of the examination.

#### Scenario: Examination whose candidates read the score alone
- **WHEN** an examination whose candidates read `score` releases an entry, and the candidate enters the access code
- **THEN** the delivery's review policy is still `none` and the candidate receives no candidate session token

#### Scenario: Examination whose candidates read their responses
- **WHEN** an examination whose candidates read `score_and_responses` makes its first release
- **THEN** its delivery's review policy is `responses`

#### Scenario: Release while a completion is not applied
- **WHEN** an attempt was completed while the assessment platform was stopped, the examination is then closed, and its first release leaves that entry out
- **THEN** the kernel refuses, as unauthenticated, a review requested with the candidate session token that entry's candidate held

#### Scenario: First release at completion
- **WHEN** an examination whose results are released `at_completion` and whose candidates read `score_and_responses` releases its first entry while 30 attempts are in progress
- **THEN** its delivery's review policy is `responses`, and the 30 candidates' next saves are recorded

### Requirement: Review policy while what candidates read changes
Once an examination has released a result, its delivery SHALL have the review policy of what its candidates read then, whatever a change of `candidates_read` or another first release did while the kernel was asked for the first. A first release that finds `candidates_read` changed since it asked the kernel SHALL release nothing before the kernel has given the policy of the new value.

#### Scenario: Slower of two first releases
- **WHEN** a first release of an examination whose candidates read the solutions waits for the kernel, `candidates_read` is changed to `score_and_responses`, another request makes the first release, and the kernel then answers the first
- **THEN** the delivery's review policy is `responses`

#### Scenario: First release whose answer came too late
- **WHEN** a first release of an examination whose candidates read the solutions waits for the kernel and gives up on its answer, `candidates_read` is changed to `score_and_responses`, another request makes the first release, and what the first asked then reaches the kernel
- **THEN** the delivery's review policy is `responses`

#### Scenario: First release cut off half-way
- **WHEN** the kernel stops once it has revoked the candidate session tokens for a first release, and the release is repeated when the kernel answers again
- **THEN** no result is released, shown, or reported before the repeat, and each is released once by it

#### Scenario: What candidates read changed during a first release
- **WHEN** `candidates_read` is changed while the kernel is asked for the release of an entry whose attempt is completed, or whose candidate keeps their result, in an examination whose results are released `at_completion`
- **THEN** the entry is released with the review policy of the new value

#### Scenario: First release as the delivery closes
- **WHEN** the assessment platform learns at once of the completion that makes the first release of an examination whose candidates read the solutions, and of the close of its delivery by the kernel
- **THEN** the delivery's review policy is `responses_and_solutions`

### Requirement: Review after release
A candidate session token for a review SHALL be issued only for a completed attempt, whose result is not cancelled, of a released entry of an examination whose candidates read their responses, so that, with the revocation of `specs/platform/admission` "Completion", the candidate of an unreleased entry holds none the kernel accepts.

#### Scenario: Review of responses
- **WHEN** an examination whose candidates read `score_and_responses` releases an entry, and the candidate enters the access code
- **THEN** the candidate receives a candidate session token with which the kernel returns each item with the candidate's response

#### Scenario: Open attempt asked for as a review
- **WHEN** an entry whose first attempt is released has a second in progress, and a browser in which its access code was entered, and which waits for admission, asks to review the second
- **THEN** the assessment platform refuses with 404, and reviews the first when asked

#### Scenario: Unreleased entry of a released examination
- **WHEN** 28 entries of an examination are released and the candidate of an unreleased entry uses a candidate session token issued during the examination
- **THEN** the kernel refuses the request as unauthenticated

### Requirement: What a candidate reads
An access code of a released entry, where candidates read anything but `nothing`, SHALL be accepted after the close, and SHALL give, for each completed attempt not cancelled, the examination's title, the completion time, the result's status, and the outcomes its candidates read (`specs/platform/examinations` "Outcomes candidates read") with labels and maxima, as the kernel's result holds them then. Where candidates read `nothing`, an access code SHALL give no part of a result, released or not.

#### Scenario: Released result
- **WHEN** a candidate whose attempt scored 32 of a declared maximum of 40 enters the access code after the release, of a test that declares no outcome for candidates
- **THEN** the candidate reads the examination's title, the completion time, and `SCORE` 32 of 40

#### Scenario: Section scores
- **WHEN** an examination's candidates read `SCORE`, `TWK`, `TIU`, and `TKP`, labelled "Total", "Tes Wawasan Kebangsaan", "Tes Intelegensia Umum", and "Tes Karakteristik Pribadi", and a released result holds 412 of 550, 95 of 150, 115 of 175, and 202 of 225
- **THEN** the candidate reads the four, in that order, each with its label, its value, and its maximum, and no other outcome of the test

#### Scenario: Score corrected after release
- **WHEN** an administrator corrects a score of a released result so that its `SCORE` becomes 33, and the candidate enters the access code again
- **THEN** the candidate reads 33 of 40

#### Scenario: Test without a declared maximum
- **WHEN** the test declares `SCORE` without a maximum and the attempt scored 32
- **THEN** the candidate reads 32 and no maximum

#### Scenario: Examination whose candidates read nothing
- **WHEN** an entry of an examination whose candidates read `nothing` is released, and a person enters its access code
- **THEN** the person is answered that the examination is closed, as for an entry that is not released, and reads no score

### Requirement: Scores without a value
A result SHALL give the outcomes its candidates read that hold a value or rest on a score still awaited (`specs/kernel/results` "Outcomes not yet settled"), the first 20 of them, so that a candidate reads no score of a part they did not take, and SHALL give no value of one that rests on such a score.

#### Scenario: Subjects a candidate chose
- **WHEN** a test declares for candidates the scores of 3 compulsory subjects and of 20 to choose from, and a result is released of a candidate who took the 3 and the last 2 of the 20
- **THEN** the candidate reads those five, in the order the test declares them, and none of the other 18

#### Scenario: Score that awaits its mark
- **WHEN** a result released at completion holds `READING` 5 and awaits the mark that gives `WRITING`, which counts as 0 until then, and the mark is then given
- **THEN** the candidate reads both labels at first, `WRITING` without a value, and its value after the mark

### Requirement: Comment of a marker
In an examination whose `marker_comments_shown` is true, a released result SHALL give its candidate, in the order of the questions, the comment of the last mark of each settled response, where its marker was told so (`specs/platform/marking` "Marker told who reads the comment"), with the question's number where every attempt has one order, and whether a score of the response was corrected since. It SHALL give no marker, no other mark, and no reason of a correction.

#### Scenario: Essay with a comment
- **WHEN** a marker records 4 for an essay, the third question, with the comment "Names the oxide, not how it formed.", and the result is released
- **THEN** the candidate reads the comment for question 3 with their score, and nothing that names the marker

#### Scenario: Comments of two markers and an adjudicator
- **WHEN** two markers record 2 and 5 for a response, a third settles it with 4, and each writes a comment
- **THEN** the candidate reads the third comment alone

#### Scenario: Score corrected after the comment
- **WHEN** an administrator corrects the score 3 of a released result to 4, with a reason
- **THEN** the candidate reads the comment, that the score was corrected after it, and not the reason

#### Scenario: Comment written before the choice
- **WHEN** two essays of an examination are marked with comments, one before `marker_comments_shown` is set to true and one after, and their results are released
- **THEN** the first candidate reads no comment, and the second reads theirs

#### Scenario: Practice essay marked after the end
- **WHEN** an attempt of a practice examination ends, the candidate reads the result, and a marker then marks the essay with a comment
- **THEN** the result holds no comment at first, and the comment once the mark is recorded

#### Scenario: Comment in no document
- **WHEN** the result of an attempt with a comment its candidate reads is read as a QTI document, and its score report is downloaded and looked up
- **THEN** none of them holds the comment

### Requirement: What a candidate is told
From the acceptance of their access code on, the entry SHALL tell a candidate what they will read, and when.

#### Scenario: Told before the release
- **WHEN** a candidate enters an examination whose candidates read `score`, and whose results are released by staff
- **THEN** the entry says that they read the score once it is released

#### Scenario: Told of the score at the end
- **WHEN** a candidate enters an examination whose candidates read `score`, and whose results are released `at_completion`
- **THEN** the entry says that they read the score as the attempt ends

### Requirement: Rescoring an examination
A request with `results:write` SHALL rescore a published or closed examination with a version of an item of the item bank in the place of the version its test presents, through the kernel, and SHALL return the kernel's refusal of a replacement the kernel does not accept. The examination SHALL report the progress of a rescoring as the kernel reports it. A final result whose processing stops with that version SHALL be final no more until a later rescoring scores it.

#### Scenario: Wrong answer key
- **WHEN** an administrator rescores a closed examination of 30 completed attempts with version 2 of the item `q7`, whose correct response differs from version 1's, and the rescoring ends
- **THEN** each attempt whose score for `q7` changed is returned with its new `SCORE`, and the candidate of a released entry reads the new score

#### Scenario: Final result that awaits its score again
- **WHEN** an administrator rescores a closed examination that ranks its entries with a version of `q7` whose response processing stops at the kernel's bound on its work (`specs/kernel/results` "Processing that stopped"), and then with one whose processing ends
- **THEN** after the first rescoring an entry that answered `q7` has no rank and a release that names it is refused with `result_not_final`, and after the second it is ranked and released

#### Scenario: Replacement the kernel refuses
- **WHEN** an administrator rescores an examination with a version of `q7` that declares another response
- **THEN** the assessment platform refuses with the kernel's reason, and no result changes

#### Scenario: Answer of the kernel lost
- **WHEN** the kernel accepts a rescoring with version 2 of the item `q7`, the assessment platform fails before it records it, and a second administrator rescores the examination with version 3 within 2 minutes
- **THEN** the audit trail holds a record of each rescoring, each naming the administrator who asked for it

#### Scenario: Rescoring the kernel never received
- **WHEN** a request to rescore an examination with the version of `q7` that an earlier rescoring put in place is lost before the kernel receives it
- **THEN** the audit trail holds the record of the earlier rescoring alone

### Requirement: Replacements and the end of a rescoring
An examination SHALL list the item versions its rescorings put in the place of those its test presents, each by the item's QTI identifier and version, as the kernel lists them for its delivery. When the kernel records the end of a rescoring, the assessment platform SHALL record one `examination.rescored` event, with itself as the actor, holding the examination with those item versions.

#### Scenario: Replacements listed
- **WHEN** an administrator reads an examination rescored with version 2 of the item `q7`
- **THEN** the examination lists version 2 of `q7` among its replacements

#### Scenario: Examination never rescored
- **WHEN** an administrator reads an examination that was never rescored
- **THEN** the examination lists no replacement

#### Scenario: Rescoring ended
- **WHEN** an administrator rescores an examination of 30 completed attempts, and the kernel's rescoring ends
- **THEN** the log holds no `examination.rescored` event while attempts remain to be re-evaluated, and one once the rescoring has ended

### Requirement: Scores a rescoring left
Where a rescoring leaves an item out of a result (`specs/kernel/results` "Items a rescoring leaves out"), the result of the attempt SHALL name with the item the version it was not scored with and the reason, `tried_more_than_once`, `shown_otherwise`, or `score_out_of_range`, until a later rescoring scores the item.

#### Scenario: Item tried more than once
- **WHEN** an administrator rescores an examination with a new version of an adaptive item, which one of two candidates tried twice and the other once, and the rescoring ends
- **THEN** the result of the first keeps its score and names that version and `tried_more_than_once` with the item, and the result of the second has its new score and names neither

#### Scenario: Item the version shows otherwise
- **WHEN** an administrator rescores an examination with a version of an item that prints another number than the one a candidate answered
- **THEN** the result of the candidate keeps its score and names that version and `shown_otherwise` with the item

#### Scenario: Mark above what the version allows
- **WHEN** an administrator rescores an examination with a version of an essay that allows 12 points at most, and the essay of a candidate holds 15
- **THEN** the result of the candidate keeps the 15 and names that version and `score_out_of_range` with the essay

#### Scenario: Item scored again by a later rescoring
- **WHEN** that examination is then rescored with a version of the item that is not adaptive
- **THEN** the result of the first candidate has the score of their last answer and names no version it was not scored with

### Requirement: Results with a score a rescoring left
The results of an examination and those of a candidate record SHALL say of each attempt whether a rescoring left the score of an item of it ("Scores a rescoring left"), and those of an examination SHALL be filterable by it. Counting a release SHALL state of how many results of the examination, but those cancelled, that is so.

#### Scenario: Results with a score left counted and found
- **WHEN** a rescoring left the score of one of the two results of an examination, and that of a cancelled one, and a later rescoring then scores each
- **THEN** the examination counts 1 such result and lists it alone after the first rescoring, and counts and lists none after the second

### Requirement: Export
The assessment platform SHALL return to a request with `results:read` the results of an examination as UTF-8 comma-separated values, a row for each attempt, with the columns `reference`, `name`, `attempt`, `attempt_id`, `status`, `started_at`, `completed_at`, `released_at`, `withdrawn`, `sections_cut_short` in an examination whose test has an adaptive section, `terminated` and `rank` in one that states a rank, `within_cut` where its rank states a cut, and one for each outcome the test declares.

#### Scenario: Export of thirty attempts
- **WHEN** an administrator exports the results of an examination with 30 attempts whose test declares `SCORE` and `PASSED`
- **THEN** the file has a header row and 30 rows, each with a `SCORE` and a `PASSED` column

#### Scenario: Export with a withdrawn entry
- **WHEN** an administrator exports the results of an examination of 2 entries with one attempt each, one of them withdrawn after its release
- **THEN** its row holds `true` as `withdrawn` beside its status, its outcomes, and when it was released, and the other `false`

#### Scenario: Export with a rank
- **WHEN** an administrator exports the results of an examination that ranks, of 3 entries with one attempt each, one of them cancelled
- **THEN** the `rank` column holds the ranks of the 2 others, and is empty in the row of the cancelled attempt, whose `status` is `cancelled`

#### Scenario: Export of a terminated attempt
- **WHEN** an administrator exports the results of an examination that ranks, of 2 entries with one attempt each, one of them terminated by an invigilator
- **THEN** its row holds `true` as `terminated` and an empty `rank`, and the other `false` and 1

#### Scenario: Export with a cut
- **WHEN** an administrator exports the results of an examination whose rank states a cut, of 3 entries with one attempt each, ranked 1 and 2 within the cut and 3 outside it
- **THEN** the `within_cut` column holds `true`, `true`, and `false`

#### Scenario: Export of a section cut short
- **WHEN** an administrator exports the results of an examination of an adaptive test, in one attempt of which its CAT engine's failure cut the sections `S1` and `S2` short, and in another none
- **THEN** the `sections_cut_short` column holds `S1 S2` in the row of the first, and is empty in the row of the other

#### Scenario: Name that holds a comma
- **WHEN** a candidate is named `Santoso, Budi`
- **THEN** the row holds the name in double quotes, as RFC 4180 writes a field that holds a comma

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

### Requirement: Turns of reading results
An instance SHALL answer at most 2 readings of one organisation's results at once, and 4 of all organisations': the lists of an examination's results and of a candidate record's, and the exports, each to its last byte. Another SHALL wait for its turn before it reads anything, for up to 10 seconds, and SHALL then be refused with 503, `temporarily_unavailable`, and `Retry-After`. No other request SHALL wait for one of these turns.

#### Scenario: Readings beyond the turns
- **WHEN** two lists of an organisation's results wait for the kernel, and its staff ask for a third, for the results of a candidate record, and for both exports
- **THEN** each of these four is refused with 503, `temporarily_unavailable`, and `Retry-After: 10` after 10 seconds, and has asked the kernel nothing; once the two lists are answered, each reading is answered again

#### Scenario: Others beside an organisation's readings
- **WHEN** two lists of an organisation's results wait for the kernel, and four more readings of them for a turn
- **THEN** a list of another organisation's results is read, a candidate of the first organisation enters, and an invigilator admits them, each without waiting for a turn

#### Scenario: A third organisation beside two busy ones
- **WHEN** two organisations have each sent 100 readings of their results, and a third organisation sends one
- **THEN** it waits behind no more than the two turns of each of them

### Requirement: Exported outcomes are not formulas
An export SHALL write a text outcome that a spreadsheet program would read as a formula, one that starts with a character `specs/platform/candidates` "Names and references are not formulas" lists, in the JSON binding of QTI values.

#### Scenario: Outcome that starts as a formula
- **WHEN** an attempt's outcome `COMMENT` is the string `=1+1`
- **THEN** its column holds `{"base":{"string":"=1+1"}}`, which a spreadsheet program shows as text

### Requirement: Release at completion
In an examination whose results are released `at_completion` (`specs/platform/examinations` "When results are released"), the assessment platform SHALL release an entry, whatever its result's status, within 10 seconds after the kernel records the completion of its attempt, or, in one whose candidates may cancel a result, when the candidate keeps it or, without a choice, at the close ("Cancelling a result").

#### Scenario: Score at the end
- **WHEN** a candidate of an examination whose results are released `at_completion` ends the attempt at 10:15:00 while 30 other attempts are in progress, and the result holds `SCORE` 412
- **THEN** by 10:15:10 the entry is released and its candidate reads 412, and the 30 attempts are still in progress

#### Scenario: Result released before its mark
- **WHEN** an attempt of that examination whose essay awaits a mark is completed, and the essay is marked an hour later
- **THEN** the entry is released at the completion with the status `awaiting_marking`, and after the mark its candidate reads the outcomes the mark changed, with the status `final`

### Requirement: Result read before the close
In an examination whose results are released `at_completion`, an access code of a released entry that has no open attempt and no attempt left SHALL be accepted before the close, SHALL leave the entry's state as it is, and SHALL return an entry token with which the candidate reads what "What a candidate reads" gives.

#### Scenario: Code entered again after the attempt
- **WHEN** a candidate whose only attempt, of an attempt limit of 1, was completed and released at 10:15 enters the access code at 10:40, in an examination whose `closes_at` is 12:00
- **THEN** the candidate reads the result, and the entry is still `completed`

### Requirement: Rank
In an examination that states a rank, the assessment platform SHALL rank each entry that is not withdrawn by its last completed attempt that is not cancelled, once its result is `final` and no choice to cancel it is open: by the rank's first outcome, highest first, then by each next outcome in turn, a NULL value below every other. Entries equal in every outcome SHALL share a rank, and the next SHALL have the rank that counts them all, as 1, 2, 2, 4. Until then, the entry SHALL have no rank.

#### Scenario: Tie broken by the next outcome
- **WHEN** an examination ranks by `SCORE` and then `TKP`, and three final results hold `SCORE` 412, 398, and 398 with `TKP` 170, 165, and 172
- **THEN** their entries have the ranks 1, 3, and 2, of 3 ranked

#### Scenario: Tie in every outcome
- **WHEN** an examination ranks by `SCORE` and then `TKP`, and four final results hold `SCORE` 400, 380, 380, and 350, the two of 380 with the same `TKP`
- **THEN** their entries have the ranks 1, 2, 2, and 4

#### Scenario: Withdrawn entry left out
- **WHEN** an examination ranks by `SCORE`, and of three final results holding 412, 398, and 380 the entry of 398 is withdrawn
- **THEN** the other two have the ranks 1 and 2, of 2 ranked

#### Scenario: Result not yet final left unranked
- **WHEN** an examination that ranks has 120 entries with a completed attempt, 1 of them awaiting a mark
- **THEN** 119 entries are ranked, and the one awaiting a mark has no rank until its result is final

#### Scenario: Last attempt awaiting a mark after a final one
- **WHEN** an entry's first attempt is final with `SCORE` 400, and its second, completed later, awaits a mark
- **THEN** the entry has no rank until the second attempt's result is final, and is then ranked by the second

#### Scenario: Second attempt before its choice
- **WHEN** an entry of an examination whose candidates may cancel a result, with an attempt limit of 2, has a first attempt kept with `SCORE` 400, and a second completed with `SCORE` 450 whose candidate has not chosen
- **THEN** the entry has no rank until the choice is made, and is then ranked by 450 if the second is kept, or by 400 if it is cancelled

### Requirement: Ranks while results change
Each change of what the ranks of an examination depend on SHALL show in them within 30 seconds, and changes alone SHALL have them computed at most once every 15 seconds, however many there are. An entry a change leaves without a rank SHALL be returned without one at once.

#### Scenario: Changes in a short time
- **WHEN** the ranks of an examination were computed at 10:00:00, and entries of it are withdrawn at 10:00:02, 10:00:05, and 10:00:09
- **THEN** the ranks are computed once for the three, no sooner than 10:00:15, and leave out all three by 10:00:32

#### Scenario: Withdrawn entry read before the next computation
- **WHEN** an administrator withdraws the first of three ranked entries, and reads the results a second later
- **THEN** the withdrawn entry has no rank

### Requirement: Ranks at a close, a release, and an export
As an examination closes, as the rank it states changes, as a request or the close releases its results, and as its results are exported, its ranks SHALL hold every change made before, so that no release and no export gives a rank from before a change.

#### Scenario: Release after the last mark
- **WHEN** in a closed examination that ranks two entries, the mark of the second makes its result final, and an administrator releases the results a second later
- **THEN** each candidate reads their rank, of 2 ranked

#### Scenario: Export after a change
- **WHEN** the first of three ranked entries is withdrawn, and an administrator exports the results a second later
- **THEN** the export gives the other two the ranks 1 and 2, and the withdrawn one none

### Requirement: No rank of a terminated attempt
An entry SHALL have no rank, and SHALL NOT be counted among the ranked, where a request of `specs/platform/invigilation` "Terminating an attempt" completed its last completed attempt, or one that only cancelled ones follow. No earlier attempt SHALL rank in its place, and a cancel of the terminated attempt's result SHALL change nothing. An attempt completed by a close or by a move SHALL be ranked as any other.

#### Scenario: Entry terminated for misconduct
- **WHEN** an examination ranks by `SCORE` with a cut of 1 place and the multiple 2, and an invigilator terminated the attempt of the first of four entries, which hold 420, 410, 400, and 390
- **THEN** the first has no rank and is neither within the cut nor outside it, and the others have the ranks 1, 2, and 3, of 3 ranked, the first two of them within the cut

#### Scenario: Terminated attempt after a final one
- **WHEN** an entry's first attempt is final with `SCORE` 400, and an invigilator terminates its second, whose result its candidate then cancels
- **THEN** the entry has no rank

#### Scenario: Attempts ended by a close or a move
- **WHEN** a close on request ends the attempt of one entry, a move that was undone completed that of another, and both results are final
- **THEN** both entries are ranked

#### Scenario: Termination the kernel refused
- **WHEN** a candidate ends their attempt as an invigilator asks to terminate it, and the kernel refuses the termination
- **THEN** the entry is ranked

### Requirement: Equal values of a rank
"Rank" SHALL compare two values of an outcome rounded to 8 decimals, so that one score computed in two ways, which floating-point arithmetic may leave as two numbers, is equal.

#### Scenario: One score computed in two ways
- **WHEN** an examination ranks by `NILAI_AKHIR`, and two final results hold the same score as 4.2 and as 4.199999999999999
- **THEN** their entries share a rank, and where that rank is the last within a cut, both are within it

### Requirement: Reading a rank
To a request with `results:read`, each entry's rank and the number of entries ranked SHALL be returned with the results of its examination. A candidate of an examination whose candidates read their rank SHALL read theirs, and the number ranked, with their result once the examination is closed, and before it SHALL read that the rank is given from the close, with the examination's `closes_at`.

#### Scenario: Rank read by a candidate
- **WHEN** a candidate whose result was released at completion reads it before the close, and again after it, in an examination whose candidates read their rank and whose `closes_at` is 2027-01-31T23:59:00Z
- **THEN** the first reading holds no rank and says that the rank is given from the close, at 2027-01-31T23:59:00Z, and the second holds the rank 2 of 119

### Requirement: Reading why an entry has no rank
The results of an examination returned to a request with `results:read` SHALL say of each attempt whether a request terminated it. A candidate whose entry "No rank of a terminated attempt" leaves without a rank SHALL NOT read that one is given from the close.

#### Scenario: Terminated attempt read by staff
- **WHEN** an administrator reads the results of an examination that ranks, in which an invigilator terminated the attempt of one entry and a close on request ended that of another
- **THEN** the first entry has no rank and its attempt is returned as terminated, and the second has its rank and its attempt is not

#### Scenario: Terminated attempt read by its candidate
- **WHEN** a candidate whose attempt was terminated reads their result before the close, in an examination whose candidates read their rank
- **THEN** the reading does not say that a rank is given

### Requirement: Cancelling a result
In an examination whose candidates may cancel a result, from the completion of an attempt until its candidate chooses or the examination closes, whichever is first, an entry token of the entry SHALL read the outcomes of "What a candidate reads" of that attempt, as its result holds them, and SHALL keep or cancel that result. A result not chosen by the close SHALL be kept.

#### Scenario: Result kept
- **WHEN** a candidate of an examination whose results are released `at_completion` keeps the result at the end of the attempt
- **THEN** the entry is released within 10 seconds, and the candidate reads the result

#### Scenario: No choice by the close
- **WHEN** a candidate closes the end page without choosing, and the examination closes at 12:00
- **THEN** the result is kept, and a choice made at 12:05 is refused with 409 and the code `choice_closed`

### Requirement: Access code while the choice is open
While a choice of "Cancelling a result" is open, an access code of the entry SHALL be accepted, SHALL leave the entry's state as it is, and SHALL return an entry token that makes the choice.

#### Scenario: Choice made in another browser
- **WHEN** a candidate whose only attempt, of an attempt limit of 1, ends at 10:20 closes the end page without choosing, and enters the access code in another browser at 10:30, before the close at 12:00
- **THEN** the candidate reads the outcomes with the choice to keep or cancel them, and the entry is still `completed`

### Requirement: Cancelled result
A cancelled result SHALL never be released, SHALL keep its outcomes with the status `cancelled` for staff, and SHALL be left out of "Rank", of the values of `specs/platform/score-board`, and of `specs/platform/cohort-scoring`. Its candidate SHALL be told, with the access code, that the result was cancelled, and SHALL read no outcome of it.

#### Scenario: Result cancelled at the end
- **WHEN** a candidate of the reference simulation of TOEFL iBT reads `READING` 4.5 and `LISTENING` 5.0 at the end of the attempt, and cancels the result
- **THEN** an administrator reads the result with the status `cancelled` and those outcomes, and the candidate who enters the access code after the close is told that the result was cancelled and reads no outcome

### Requirement: Choice of a result is final
A choice to keep or cancel a result SHALL NOT change: the same choice repeated SHALL have the effect of one, the other choice SHALL be refused with 409 and the code `result_chosen`, also after the close, and a first choice after the close with 409 and the code `choice_closed`.

#### Scenario: Choice repeated and changed
- **WHEN** a candidate cancels a result, the request is repeated, and the candidate then keeps it
- **THEN** the result is cancelled once, and the keeping is refused with 409 and the code `result_chosen`

#### Scenario: Cancel after a kept result is released
- **WHEN** a candidate of an examination whose results are released `at_completion` keeps the result, the entry is released, and the candidate then cancels it
- **THEN** the cancel is refused with 409 and the code `result_chosen`, and the result stays released

### Requirement: Solutions after the close
Where an examination's candidates read `score_responses_and_solutions` and its `solutions_shown` is `at_close`, the assessment platform SHALL give its delivery the review policy `responses_and_solutions` from the later of its first release and its close, and not before, so that no candidate still answering learns a solution from one who has finished.

#### Scenario: First release at completion with solutions
- **WHEN** a candidate of an examination whose results are released `at_completion` and whose candidates read `score_responses_and_solutions` ends their attempt at 10:20, the first of the examination, while 40 others are still answering, and the examination closes at 11:40
- **THEN** from 10:20 the delivery's review policy is `responses` and the candidate reads their responses without the solutions, and from 11:40 it is `responses_and_solutions` and they read the solutions too

#### Scenario: Release by staff with solutions
- **WHEN** an examination whose results are released by staff and whose candidates read `score_responses_and_solutions` makes its first release after its close
- **THEN** its delivery's review policy is `responses_and_solutions`

### Requirement: Solutions at completion
Where an examination's `solutions_shown` is `at_completion`, the assessment platform SHALL give each attempt the review policy `responses_and_solutions` of `specs/kernel/review` "Review policy of an attempt" as its entry is released, and SHALL leave the delivery's own policy `responses` until the close, and `responses_and_solutions` from it.

#### Scenario: Window open for a month
- **WHEN** a candidate of such an examination, open from 1 to 31 March, ends their attempt on 2 March while others have not begun
- **THEN** on 2 March they read their responses, the solutions, and each question's explanation, and a candidate who has not finished reads none

### Requirement: Cut by rank
In an examination whose rank states a cut (`specs/platform/examinations` "Cut of a rank"), the assessment platform SHALL place a ranked entry within the cut when its result holds the cut's `eligible` outcome true, where the cut names one, and fewer such entries rank above it than the cut's places times its multiple, rounded down; every entry tied at the cut is thus within it. Every other ranked entry SHALL be outside the cut, and an entry without a rank neither.

#### Scenario: Three times the places, with a tie at the cut
- **WHEN** a cut of 2 places and the multiple 3 applies to 10 ranked entries whose ranks are 1, 2, 3, 4, 5, 6, 6, 8, 9, and 10
- **THEN** the 7 entries of the ranks 1 to 6 are within the cut, and the 3 others outside it

#### Scenario: Multiple that leaves a fraction
- **WHEN** a cut of 7 places and the multiple 1.5 applies to 12 entries ranked 1 to 12
- **THEN** the entries ranked 1 to 10 are within the cut, and those ranked 11 and 12 outside it

#### Scenario: Entry below a threshold
- **WHEN** a cut of 1 place and the multiple 2, whose `eligible` is `LULUS_PG`, applies to entries ranked 1, 2, and 3, of which the first holds `LULUS_PG` false
- **THEN** the entries ranked 2 and 3 are within the cut, and the first outside it

#### Scenario: Entry without a rank at the cut
- **WHEN** an entry of that examination awaits a mark
- **THEN** it is neither within the cut nor outside it, and is not counted for the others

### Requirement: Reading the cut
To a request with `results:read`, whether each entry is within the cut, and how many are, SHALL be returned with the results of its examination. A candidate who reads their rank ("Reading a rank") SHALL read with it whether they are within the cut, with its label, and words of their locale saying that the cut applies that rule of the testing programme and is no decision of its owner.

#### Scenario: Cut read by a candidate
- **WHEN** a candidate ranked 2 of 119, within a cut labelled "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13", reads their result after the close
- **THEN** the candidate reads the rank 2 of 119, that they are within the cut, the label, and that the cut applies the programme's rule and is no decision of its owner

#### Scenario: Cut read by staff
- **WHEN** an administrator reads the results of that examination, in which 360 entries are within the cut
- **THEN** each entry is returned within the cut or outside it, with 360 within it
